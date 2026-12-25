mod decor;

use glam::DVec3;
use plugins::color::Color;
use plugins::objects::{Dance, Gender, Look};
use plugins::overlay::Anchor;
use plugins::room::{Atmosphere, FurniId, Light as Lamp, Things};
use proto::messages::UnitKind;

pub use self::decor::Decor;
use self::decor::{Costume, GhostFurni, Layer};
use super::desk::things::{degrees, poster};
use super::running::Running;
use crate::host::{Ctx, Event, ROOM_ZOOM_SCALES, State};
use crate::modules::game_avatar::carry::CarriedItem;
use crate::modules::game_avatar::{Unit, UnitEffect, own_unit};
use crate::scene::dressing::{Dress, Dressing, Ghost, GhostLook, Place, Touch, Visibility};
use crate::scene::lighting::{Air, Holder, OwnLamp};
use crate::engine::pick::Target;
use crate::scene::painter::UNDYED;

const ADVERT: &str = "ads_mpu";
const HASH_FACTOR: u64 = 31;
const MOST_SHARE: u8 = 200;
const WHOLE_SHARE: u8 = 100;
const LONGEST_REACH: f32 = 12.0;
const LARGEST_HEIGHT: f32 = 40.0;

struct Person<'a> {
    unit: &'a Unit,
    is_me: bool,
    is_friend: bool,
}

fn wears(unit: &Unit, look: &Look) -> bool {
    let is_girl = unit.info.sex.eq_ignore_ascii_case("f");
    unit.info.figure == look.figure && is_girl == (look.gender == Gender::Female)
}

impl Person<'_> {
    fn fits(&self, things: &Things) -> bool {
        let info = &self.unit.info;
        let is_other = info.kind == UnitKind::User && !self.is_me;
        match things {
            Things::Me => self.is_me,
            Things::Users => is_other,
            Things::Friends => self.is_friend,
            Things::Bots => matches!(info.kind, UnitKind::Bot | UnitKind::RentableBot),
            Things::Pets => info.kind == UnitKind::Pet,
            Things::Named(name) => info.name.eq_ignore_ascii_case(name),
            Things::Wearing(look) => is_other && wears(self.unit, look),
            Things::PointsUpTo(points) => is_other && info.achievement_score <= *points,
            Things::One(index) => info.index == *index,
            Things::Furni | Things::Adverts | Things::OwnedBy(_) | Things::Class(_) | Things::OneFurni(_) => false,
        }
    }
}

fn furni_fits(things: &Things, id: FurniId, class: &str, owner: &str) -> bool {
    match things {
        Things::Furni => true,
        Things::Adverts => class.starts_with(ADVERT),
        Things::OwnedBy(name) => owner.eq_ignore_ascii_case(name),
        Things::Class(code) => class == code,
        Things::OneFurni(one) => *one == id,
        _ => false,
    }
}

fn steps_of(dance: Dance) -> Option<u8> {
    (dance != Dance::Stop).then_some(dance as u8)
}

fn dress(costume: Costume, now_ms: f64) -> Dress {
    let Costume { paint, direction, dance, state } = costume;
    Dress {
        visibility: if paint.hidden == Some(true) { Visibility::Hidden } else { Visibility::Shown },
        touch: paint.untouchable.map_or(Touch::Usual, |is_through| if is_through { Touch::Through } else { Touch::Solid }),
        opacity: paint.opacity.map_or(1.0, |percent| f64::from(percent) / 100.0),
        dye: paint.tint.map_or(UNDYED, Color::number),
        outline: paint.outline.map(|color| color.number()),
        effect: paint.effect.map(|id| UnitEffect::worn(id, now_ms)),
        direction: direction.map(degrees),
        dance: dance.map(steps_of),
        state,
        carried: paint.hand_item.map(|id| CarriedItem::received(i32::try_from(id).unwrap_or(0), now_ms)),
    }
}

fn share(percent: u8, most: u8) -> f32 {
    f32::from(percent.min(most)) / 100.0
}

fn channels(color: Color) -> [f32; 3] {
    let number = color.number();
    [16, 8, 0].map(|shift| ((number >> shift) & 0xFF) as f32 / 255.0)
}

fn own_lamp(id: u32, lamp: &Lamp) -> Option<OwnLamp> {
    let on = match lamp.on {
        Anchor::Tile(tile) => Holder::Tile(tile.x, tile.y),
        Anchor::User(index) => Holder::Object(Target::Unit(index)),
        Anchor::Furni(FurniId { number, on_wall: false }) => Holder::Object(Target::Furni(number)),
        Anchor::Furni(FurniId { number, on_wall: true }) => Holder::Object(Target::WallItem(number)),
        Anchor::Corner(_) => return None,
    };
    let is_real = lamp.reach.is_finite() && lamp.height.is_finite();
    is_real.then(|| OwnLamp {
        seed: id,
        on,
        color: channels(lamp.color),
        strength: share(lamp.strength, MOST_SHARE),
        reach: lamp.reach.clamp(0.0, LONGEST_REACH),
        height: lamp.height.clamp(-LARGEST_HEIGHT, LARGEST_HEIGHT),
        flicker: share(lamp.flicker, WHOLE_SHARE),
    })
}

fn air(atmosphere: Atmosphere) -> Air {
    let Atmosphere { ambient, lamps, halo, brightness, contrast, saturation, tint, vignette } = atmosphere;
    let most = |percent: Option<u8>| percent.map(|percent| share(percent, MOST_SHARE));
    Air {
        ambient: ambient.map(|(color, brightness)| channels(color).map(|channel| channel * f32::from(brightness) / 255.0)),
        lamps: most(lamps),
        halo: most(halo),
        brightness: most(brightness),
        contrast: most(contrast),
        saturation: most(saturation),
        tint: tint.map(channels),
        vignette: vignette.map(|percent| share(percent, WHOLE_SHARE)),
    }
}

fn over(before: Option<Costume>, last: Costume) -> Option<Costume> {
    Some(before.map_or(last, |before| before.over(last)))
}

fn mixed<'a>(plugins: impl Iterator<Item = &'a [Layer]>, fits: impl Fn(&Things) -> bool) -> Option<Costume> {
    let own = plugins.filter_map(|layers| {
        layers.iter().filter(|layer| fits(&layer.things)).fold(None, |before, layer| match layer.is_bare {
            true => (layer.costume != Costume::default()).then_some(layer.costume),
            false => over(before, layer.costume),
        })
    });
    own.fold(None, over)
}

fn keep_clocks(dress: &mut Dress, before: Option<&Dress>) {
    let Some(before) = before else { return };
    if let (Some(new), Some(old)) = (&mut dress.effect, before.effect)
        && new.id == old.id
    {
        *new = old;
    }
    if let (Some(Some(new)), Some(Some(old))) = (&mut dress.carried, before.carried)
        && new.item == old.item
    {
        *new = old;
    }
}

fn paints(plugins: &[Running]) -> impl Iterator<Item = &[Layer]> + Clone {
    plugins.iter().filter(|plugin| plugin.is_well()).map(|plugin| plugin.decor().paints.as_slice())
}

fn dress_units(state: &mut State, plugins: &[Running], now_ms: f64) {
    let me = own_unit(state);
    let before = std::mem::take(&mut state.dressing.units);
    let mut units = ahash::AHashMap::new();
    for (&index, unit) in &state.units.map {
        let is_friend = unit.info.kind == UnitKind::User && state.friends.contains_key(&unit.info.web_id);
        let asked = Person { unit, is_me: me == Some(index), is_friend };
        if let Some(paint) = mixed(paints(plugins), |things| asked.fits(things)) {
            let mut dress = dress(paint, now_ms);
            keep_clocks(&mut dress, before.get(&index));
            units.insert(index, dress);
        }
    }
    state.dressing.units = units;
}

fn dress_furni(state: &mut State, plugins: &[Running], now_ms: f64) {
    let Dressing { floor, wall, .. } = &mut state.dressing;
    let before = std::mem::take(floor);
    wall.clear();
    for (&number, furni) in &mut state.furni.floor {
        let id = FurniId { number, on_wall: false };
        if let Some(paint) = mixed(paints(plugins), |things| furni_fits(things, id, &furni.class, &furni.object.owner_name)) {
            floor.insert(number, dress(paint, now_ms));
        }
        let is_turned = |dress: Option<&Dress>| dress.is_some_and(|dress| dress.direction.is_some());
        if is_turned(before.get(&number)) && !is_turned(floor.get(&number)) {
            furni.visual.set_direction(furni.object.direction);
        }
    }
    for (&number, item) in &state.furni.wall {
        let id = FurniId { number, on_wall: true };
        if let Some(paint) = mixed(paints(plugins), |things| furni_fits(things, id, &item.class, &item.owner_name)) {
            wall.insert(number, dress(paint, now_ms));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Seen {
    plugins: u64,
    arrivals: u64,
    furni: u64,
    friends: usize,
}

#[derive(Default)]
pub struct Scenery {
    seen: Seen,
    ghosts: Vec<GhostFurni>,
    is_stale: bool,
    has_own_size: bool,
    turned_from: Option<bool>,
}

impl Scenery {
    fn is_left_turned(&mut self, now: Option<bool>, is_mirrored: bool) -> bool {
        let before = std::mem::replace(&mut self.turned_from, now);
        now.is_none() && before.is_some_and(|before| before != is_mirrored)
    }

    pub fn leave_room(&mut self) {
        self.turned_from = None;
    }

    pub fn received(&mut self, packet: &str) {
        self.is_stale |= matches!(packet, "UserChange" | "UserNameChanged");
    }

    pub fn refresh(&mut self, ctx: &mut Ctx, plugins: &[Running]) {
        let state = &*ctx.state;
        let decors = || plugins.iter().filter(|plugin| plugin.is_well()).map(|plugin| plugin.decor());
        let plugins_now = decors().fold(0u64, |sum, decor| sum.wrapping_mul(HASH_FACTOR).wrapping_add(decor.revision));
        let has_changed = plugins_now != self.seen.plugins;
        if !has_changed && decors().all(|decor| decor.paints.is_empty()) {
            return;
        }
        let now =
            Seen { plugins: plugins_now, arrivals: state.units.arrivals(), furni: state.furni.revision, friends: state.friends.len() };
        let is_stale = std::mem::take(&mut self.is_stale) || has_changed;
        let time = ctx.time() * 1000.0;
        if is_stale || (now.arrivals, now.friends) != (self.seen.arrivals, self.seen.friends) {
            dress_units(ctx.state, plugins, time);
        }
        if has_changed || now.furni != self.seen.furni {
            dress_furni(ctx.state, plugins, time);
        }
        if has_changed {
            self.furnish(ctx.state, plugins);
            let had_own_size = std::mem::replace(&mut self.has_own_size, decors().any(|decor| decor.has_own_size));
            let screen = &ctx.state.screen;
            if had_own_size && !self.has_own_size && !ROOM_ZOOM_SCALES.contains(&screen.room_scale) {
                let level = screen.room_level;
                ctx.emit(Event::Zoom { level });
            }
            let turned_from = decors().find_map(|decor| decor.turned_from);
            if self.is_left_turned(turned_from, ctx.state.screen.mirrored) {
                ctx.emit(Event::MirrorRoom);
            }
        }
        self.seen = now;
    }

    fn furnish(&mut self, state: &mut State, plugins: &[Running]) {
        let decors = || plugins.iter().filter(|plugin| plugin.is_well()).map(|plugin| plugin.decor());
        let hidden = |part: fn(&Decor) -> Visibility| {
            if decors().any(|decor| part(decor) == Visibility::Hidden) { Visibility::Hidden } else { Visibility::Shown }
        };
        let (walls, ground) = (hidden(|decor| decor.walls), hidden(|decor| decor.ground));
        if !decors().flat_map(|decor| &decor.ghosts).eq(&self.ghosts) {
            self.ghosts = decors().flat_map(|decor| &decor.ghosts).cloned().collect();
            let hangs = |code: &str| {
                state
                    .boot
                    .as_ref()
                    .is_some_and(|boot| boot.gamedata.furnidata.find_wall(code).is_some() || poster(&boot.gamedata, code).is_some())
            };
            let mut before = std::mem::take(&mut state.dressing.ghosts);
            let shown = self.ghosts.iter().zip(0..).filter_map(|(GhostFurni { ghost, .. }, seed)| {
                let view = state.room.as_ref()?;
                let (x, y, degrees) = (ghost.tile.x, ghost.tile.y, degrees(ghost.direction));
                let (place, degrees) = if hangs(&ghost.code) {
                    let wall = view.wall_behind((x, y), degrees)?;
                    (Place::Wall(wall.point), wall.direction)
                } else {
                    let height = ghost.height.filter(|height| height.is_finite()).map_or_else(|| view.floor_z(x, y), f64::from);
                    (Place::Floor(DVec3::new(f64::from(x), f64::from(y), height)), degrees)
                };
                let look = GhostLook { class: ghost.code.clone(), degrees, state: ghost.state };
                let known = before.iter().position(|ghost| ghost.look == look).map(|at| before.swap_remove(at));
                let shown = known.unwrap_or_else(|| Ghost::new(look, place, seed));
                Some(shown.dressed(place, dress(Costume { paint: ghost.paint, ..Costume::default() }, 0.0)))
            });
            let shown = shown.collect();
            state.dressing.ghosts = shown;
        }
        let dressing = &mut state.dressing;
        (dressing.walls, dressing.ground) = (walls, ground);
        dressing.light = decors().filter_map(|decor| decor.light).next_back();
        dressing.lamps.clear();
        dressing.lamps.extend(decors().flat_map(|decor| &decor.lamps).filter_map(|(id, lamp)| own_lamp(*id, lamp)));
        dressing.air = decors().map(|decor| decor.atmosphere).reduce(|before, last| before.over(last)).map(air).unwrap_or_default();
        dressing.background = decors().filter_map(|decor| decor.background).next_back();
        dressing.followed = decors().filter_map(|decor| decor.followed).next_back();
    }
}

#[cfg(test)]
mod tests {
    use plugins::room::{Guise, Paint};

    use super::*;

    #[test]
    fn the_last_paint_of_the_same_things_goes_to_the_end() {
        let mut decor = Decor::default();
        decor.paint(&Things::Users, Paint::new().hide());
        decor.paint(&Things::One(3), Paint::new().show());
        let before = decor.revision;
        decor.paint(&Things::One(3), Paint::new().show());
        assert_eq!(decor.revision, before);
        assert_eq!(seen(&[&decor]), Some(Paint::new().show()));
        decor.paint(&Things::Users, Paint::new().tint(Color::RED));
        assert_eq!(decor.paints.last().map(|layer| layer.costume.paint), Some(Paint::new().hide().tint(Color::RED)));
    }

    fn seen(decors: &[&Decor]) -> Option<Paint> {
        worn(decors).map(|costume| costume.paint)
    }

    fn worn(decors: &[&Decor]) -> Option<Costume> {
        mixed(decors.iter().map(|decor| decor.paints.as_slice()), |things| matches!(things, Things::Users | Things::One(3)))
    }

    #[test]
    fn what_a_plugin_pretends_joins_its_paint_and_goes_with_it() {
        let mut decor = Decor::default();
        decor.pretend(&Things::Users, Guise::Dance(Dance::Rollie));
        decor.paint(&Things::Users, Paint::new().opacity(50));
        decor.pretend(&Things::One(3), Guise::Dance(Dance::Stop));
        decor.pretend(&Things::One(3), Guise::Direction(plugins::room::Direction::South));
        let dressed = dress(worn(&[&decor]).expect("they are painted"), 0.0);
        assert_eq!((dressed.dance, dressed.direction, dressed.opacity), (Some(None), Some(180), 0.5));
        decor.clean(&Things::One(3));
        assert_eq!(worn(&[&decor]), None);
        assert_eq!([Dance::Stop, Dance::Normal, Dance::Rollie].map(steps_of), [None, Some(1), Some(4)]);
    }

    #[test]
    fn a_clean_user_is_as_usual_whoever_was_painted_with_them() {
        let (mut decor, mut other) = (Decor::default(), Decor::default());
        decor.paint(&Things::Users, Paint::new().hide());
        decor.clean(&Things::One(3));
        assert_eq!(seen(&[&decor]), None);
        decor.paint(&Things::One(3), Paint::new().tint(Color::RED));
        assert_eq!(seen(&[&decor]), Some(Paint::new().tint(Color::RED)));
        other.paint(&Things::Users, Paint::new().opacity(50));
        assert_eq!(seen(&[&other, &decor]), Some(Paint::new().opacity(50).tint(Color::RED)));
        decor.paint(&Things::Users, Paint::new().hide());
        assert_eq!(seen(&[&decor]), Some(Paint::new().tint(Color::RED).hide()));
        decor.clean(&Things::Users);
        decor.clean(&Things::One(3));
        assert_eq!((seen(&[&decor]), decor.paints.len()), (None, 0));
    }

    #[test]
    fn leaving_the_room_forgets_what_was_only_in_it() {
        let mut decor = Decor::default();
        decor.paint(&Things::Bots, Paint::new().hide());
        decor.paint(&Things::One(3), Paint::new().hide());
        decor.place_ghost(plugins::room::Ghost::new("chair", (1, 2)));
        decor.follow(Some(3));
        decor.leave_room();
        assert_eq!((decor.paints.len(), decor.ghosts.len(), decor.followed), (1, 0, None));
    }

    #[test]
    fn each_ghost_is_changed_and_taken_away_alone() {
        let ghost = |height: f32| plugins::room::Ghost::new("chair", (1, 2)).height(height);
        let mut decor = Decor::default();
        let (first, second) = (decor.place_ghost(ghost(0.0)), decor.place_ghost(ghost(1.0)));
        decor.change_ghost(first, ghost(3.0));
        let revision = decor.revision;
        decor.change_ghost(first, ghost(3.0));
        assert_eq!(decor.revision, revision, "the same ghost changes nothing");
        decor.remove_ghost(second);
        assert_eq!(decor.ghosts.iter().map(|shown| (shown.id, shown.ghost.height)).collect::<Vec<_>>(), [(first, Some(3.0))]);
        decor.clean_all();
        assert!(decor.place_ghost(ghost(0.0)) > second, "an old number never moves a new ghost");
    }

    #[test]
    fn the_lights_of_a_plugin_change_alone_and_end_with_the_room() {
        let lamp = Lamp::on((3, 4)).color(Color::rgb(255, 0, 51)).strength(250).reach(90.0).flicker(40);
        let mut decor = Decor::default();
        let (first, second) = (decor.place_lamp(lamp), decor.place_lamp(lamp.reach(2.0)));
        let shown = own_lamp(first, &lamp).expect("it is on a tile");
        assert_eq!((shown.on, shown.color, shown.strength, shown.reach), (Holder::Tile(3, 4), [1.0, 0.0, 0.2], 2.0, LONGEST_REACH));
        assert!(own_lamp(1, &lamp.reach(f32::NAN)).is_none());
        decor.remove_lamp(first);
        decor.atmosphere(Atmosphere::new().contrast(120));
        decor.leave_room();
        assert!(decor.lamps.is_empty() && decor.place_lamp(lamp) > second);
        assert_eq!(air(decor.atmosphere), Air { contrast: Some(1.2), ..Air::default() });
        decor.clean_all();
        assert_eq!(air(decor.atmosphere), Air::default());
    }

    #[test]
    fn a_room_a_plugin_mirrored_is_turned_back_unless_the_player_did_it_before() {
        let mut decor = Decor::default();
        decor.turn(false);
        decor.turn(true);
        decor.clean_all();
        assert_eq!(decor.turned_from, Some(false), "how it was before the first time");
        let left = |before: Option<bool>, is_mirrored: bool| {
            let mut scenery = Scenery { turned_from: before, ..Scenery::default() };
            scenery.is_left_turned(None, is_mirrored)
        };
        assert!(left(Some(false), true) && left(Some(true), false));
        assert!(!left(Some(false), false) && !left(None, true));
        let mut scenery = Scenery { turned_from: Some(true), ..Scenery::default() };
        scenery.leave_room();
        assert!(!scenery.is_left_turned(None, false), "another room begins as it is");
    }

    #[test]
    fn a_furni_is_found_by_its_code_its_owner_or_itself() {
        let id = FurniId { number: 4, on_wall: true };
        let fits = |things: Things| furni_fits(&things, id, "lamp*2", "Pip");
        assert!(
            fits(Things::Furni)
                && fits(Things::Class("lamp*2".into()))
                && fits(Things::OwnedBy("pip".into()))
                && fits(Things::OneFurni(id))
        );
        assert!(!fits(Things::Class("lamp".into())) && !fits(Things::OneFurni(FurniId { on_wall: false, ..id })) && !fits(Things::Users));
    }
}
