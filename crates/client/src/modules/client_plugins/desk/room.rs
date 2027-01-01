use assets::furni::FurniModel;
use assets::gamedata::base_class;
use plugins::api::{FurnitureHost, RoomHost, Vote};
use plugins::objects::Tile;
use plugins::color::Color;
use plugins::room::{Alike, Bot, CarriedSpot, Direction, Furni, FurniClass, FurniId, FurniLook, FurniShape, FurniSpot, Pet, Photo, RoomInfo, WallSpot};

use super::Desk;
use super::clock::date_of;
use super::things::{EIGHTH, bot_of, class_of, degrees, everybody, furni_id, furni_of, kind_named, kinds_with, object_of, pet_of, poster, room_of, spot_asked, spot_told};
use crate::engine::pick::Target;
use crate::host::{Event, Placement, State, ToolbarIcon};
use crate::imaging::photos::data::{PhotoData, PhotoKind, PhotoSource};
use crate::modules::game_furni::actions::{self, UseFrom};
use crate::modules::game_furni::carried::CarriedLike;
use crate::modules::game_furni::moving::{CUSTOM_STACK_HEIGHT, FurniMove, Reach, oriented};
use crate::modules::game_furni::recolor;
use crate::modules::game_navigator::open_room;
use crate::modules::game_room::click::Touched;
use crate::modules::game_room::picked_at;
use crate::modules::game_walk;
use proto::messages;

const FULL_TURN: i32 = 360;
const HIGHEST_STACK: f32 = 80.0;
const CENTIMETERS: f32 = 100.0;
const STACKING_TILES: [&str; 2] = ["tile_stackmagic", "tile_walkmagic"];

impl Desk<'_, '_> {
    pub(super) fn can_touch(&self, target: Target) -> bool {
        let state = &*self.ctx.state;
        let is_there = match target {
            Target::Furni(id) => state.furni.floor.contains_key(&id),
            Target::WallItem(id) => state.furni.wall.contains_key(&id),
            Target::Unit(index) => state.units.get(index).is_some(),
        };
        is_there && state.clickable(target) && !state.spectator.is_watching()
    }
}

struct Footprint {
    size: (i32, i32),
    is_stacking_tile: bool,
}

// The logic of a furni is only known once its pictures have arrived, and a plugin moves a stacking tile as soon as it is placed.
fn footprint_of(state: &State, code: &str) -> Option<Footprint> {
    let kind = state.boot.as_ref()?.gamedata.furnidata.find_floor(code)?;
    let model = state.assets.peek(base_class(code)).and_then(|loaded| loaded.library.furni.as_ref());
    let is_named_so = || STACKING_TILES.iter().any(|name| code.starts_with(name));
    let is_stacking_tile = model.map_or_else(is_named_so, |model| &*model.logic_type == CUSTOM_STACK_HEIGHT);
    Some(Footprint { size: (kind.xdim.max(1) as i32, kind.ydim.max(1) as i32), is_stacking_tile })
}

impl Desk<'_, '_> {
    fn answer_door(&mut self, name: &str, is_welcome: bool) {
        self.ctx.send("LetUserIn", |w| {
            w.str(name).bool(is_welcome);
        });
    }
}

impl RoomHost for Desk<'_, '_> {
    fn info(&mut self) -> Option<RoomInfo> {
        room_of(self.ctx.state)
    }

    fn go(&mut self, id: i32) {
        self.ctx.send("GetGuestRoom", |w| {
            w.int(id).int(0).int(1);
        });
    }

    fn go_home(&mut self) {
        self.ctx.emit(Event::Toolbar(ToolbarIcon::Home));
    }

    fn leave(&mut self) {
        self.ctx.emit(Event::LeaveToHotelView);
    }

    fn reload(&mut self) {
        if let Some(id) = self.ctx.state.room.as_ref().map(|room| room.room_id) {
            open_room(self.ctx, id);
        }
    }

    fn let_in(&mut self, name: &str) {
        self.answer_door(name, true);
    }

    fn refuse(&mut self, name: &str) {
        self.answer_door(name, false);
    }

    fn height(&mut self, Tile { x, y }: Tile) -> Option<f32> {
        let view = self.ctx.state.room.as_ref()?;
        view.room_tile_height(x, y).map(|floor| floor.max(view.tile_height(x, y)) as f32)
    }

    fn tiles(&mut self) -> Vec<Tile> {
        let Some(view) = &self.ctx.state.room else { return Vec::new() };
        let (width, length) = view.size();
        let all = (0..length).flat_map(|y| (0..width).map(move |x| Tile { x, y }));
        all.filter(|tile| view.room_tile_height(tile.x, tile.y).is_some()).collect()
    }

    fn can_like(&mut self) -> bool {
        self.ctx.state.room.is_some() && self.kept.records.borrow().can_like
    }

    fn like(&mut self) {
        if self.can_like() {
            self.kept.records.borrow_mut().can_like = false;
            self.ctx.emit(Event::LikeRoom);
        }
    }

    fn vote(&mut self, vote: Vote) {
        let vote = if vote == Vote::Dislike { messages::Vote::Dislike } else { messages::Vote::Like };
        self.ctx.emit(Event::AnswerQuiz(vote));
    }

    fn bots(&mut self) -> Vec<Bot> {
        everybody(self.ctx.state, bot_of)
    }

    fn pets(&mut self) -> Vec<Pet> {
        everybody(self.ctx.state, pet_of)
    }

    fn floor_height(&mut self, Tile { x, y }: Tile) -> Option<f32> {
        self.ctx.state.room.as_ref()?.room_tile_height(x, y).map(|height| height as f32)
    }

    fn way(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        game_walk::way(self.ctx.state, (from.x, from.y), (to.x, to.y)).into_iter().map(Tile::from).collect()
    }
}

fn ids(state: &State) -> impl Iterator<Item = FurniId> {
    let floor = state.furni.floor.keys().map(|&number| FurniId { number, on_wall: false });
    floor.chain(state.furni.wall.keys().map(|&number| FurniId { number, on_wall: true }))
}

fn collected(state: &State, wanted: impl Fn(FurniId) -> bool) -> Vec<Furni> {
    let mut found: Vec<FurniId> = ids(state).filter(|&id| wanted(id)).collect();
    found.sort_unstable();
    found.into_iter().filter_map(|id| furni_of(state, id)).collect()
}

fn code_of(state: &State, id: FurniId) -> &str {
    let number = &id.number;
    let class = if id.on_wall {
        state.furni.wall.get(number).map(|item| &item.class)
    } else {
        state.furni.floor.get(number).map(|furni| &furni.class)
    };
    class.map_or("", |class| class)
}

fn photo_of(source: &PhotoSource, data: &str, kind: PhotoKind) -> Option<Photo> {
    let photo = PhotoData::parse(data).filter(|photo| photo.image_name().is_some())?;
    Some(Photo {
        author: photo.creator_name(),
        author_id: photo.creator_id(),
        taken: photo.taken_ms().and_then(|taken| jiff::Timestamp::from_millisecond(taken).ok()).map(date_of),
        text: photo.text("m", Some("caption")),
        address: source.image_url(&photo, kind),
    })
}

impl FurnitureHost for Desk<'_, '_> {
    fn all(&mut self) -> Vec<Furni> {
        collected(self.ctx.state, |_| true)
    }

    fn named(&mut self, name: &str) -> Vec<Furni> {
        let state = &*self.ctx.state;
        let Some(boot) = &state.boot else { return Vec::new() };
        let wanted = name.to_lowercase();
        let known = &boot.gamedata.furnidata;
        let is_named = |id: FurniId| {
            let kind = if id.on_wall {
                state.furni.wall.get(&id.number).and_then(|item| known.wall(item.type_id))
            } else {
                state.furni.floor.get(&id.number).and_then(|furni| known.floor(furni.object.type_id))
            };
            kind.is_some_and(|kind| kind.name.to_lowercase() == wanted)
        };
        collected(state, |id| code_of(state, id).eq_ignore_ascii_case(name) || is_named(id))
    }

    fn near(&mut self, tile: Tile, distance: i32) -> Vec<Furni> {
        let state = &*self.ctx.state;
        collected(state, |id| {
            let object = state.furni.floor.get(&id.number).filter(|_| !id.on_wall).map(|furni| &furni.object);
            object.is_some_and(|object| tile.distance_to(Tile { x: object.x, y: object.y }) <= distance)
        })
    }

    fn selected(&mut self) -> Option<Furni> {
        furni_of(self.ctx.state, furni_id(self.ctx.state.selected?)?)
    }

    fn under_pointer(&mut self) -> Option<Furni> {
        let state = &*self.ctx.state;
        let (x, y) = (state.ui.mouse.0 as f32, state.ui.mouse.1 as f32);
        let target = picked_at(state, x, y).filter(|_| !state.over_ui(x, y))?;
        furni_of(state, furni_id(target)?)
    }

    fn with_id(&mut self, id: FurniId) -> Option<Furni> {
        furni_of(self.ctx.state, id)
    }

    fn of_class(&mut self, code: &str) -> Vec<Furni> {
        let state = &*self.ctx.state;
        collected(state, |id| code_of(state, id) == code)
    }

    fn class_named(&mut self, name: &str) -> Option<FurniClass> {
        let gamedata = &self.ctx.state.boot.as_ref()?.gamedata;
        if let Some(poster) = poster(gamedata, &name.to_lowercase()) {
            return Some(poster);
        }
        kind_named(gamedata, name, |_| true).map(|(kind, on_wall)| class_of(kind, on_wall))
    }

    fn search_classes(&mut self, words: &str) -> Vec<FurniClass> {
        self.ctx.state.boot.as_ref().map(|boot| kinds_with(&boot.gamedata, words, |_| true)).unwrap_or_default()
    }

    fn photo(&mut self, id: FurniId) -> Option<Photo> {
        let state = &*self.ctx.state;
        let item = state.furni.wall.get(&id.number).filter(|_| id.on_wall)?;
        let source = PhotoSource::configured(&state.boot.as_ref()?.gamedata.variables);
        photo_of(&source, &item.data, PhotoKind::of(&item.class))
    }

    fn use_it(&mut self, id: FurniId) {
        if self.can_touch(object_of(id)) && self.ctx.state.placing.is_none() {
            self.ctx.emit(Event::UseObject { target: object_of(id), from: UseFrom::Room(room::furni::SpriteTag::Plain) });
        }
    }

    fn click(&mut self, id: FurniId) {
        if self.can_touch(object_of(id)) {
            self.ctx.emit(Event::Touch(Touched::Object(object_of(id))));
        }
    }

    fn shape(&mut self, code: &str) -> Option<FurniShape> {
        let state = &*self.ctx.state;
        let furnidata = &state.boot.as_ref()?.gamedata.furnidata;
        let kind = furnidata.find_floor(code).or_else(|| furnidata.find_wall(code))?;
        let model = state.assets.peek(base_class(code)).and_then(|loaded| loaded.library.furni.as_ref());
        let directions = model.map(|model| model.directions.iter().map(|&degrees| Direction::of_degrees(degrees.into())).collect());
        Some(FurniShape { height: kind.height as f32, directions: directions.unwrap_or_default() })
    }

    fn carry_at(&mut self, height: Option<f32>) {
        self.kept.loans.carry_at(self.ctx, height.filter(|height| height.is_finite()).map(f64::from));
    }

    fn palette(&mut self, id: FurniId) -> Vec<Color> {
        if id.on_wall {
            return Vec::new();
        }
        recolor::palette_of(self.ctx.state, id.number).into_iter().map(Color::of).collect()
    }

    fn color(&mut self, id: FurniId) -> Option<Color> {
        recolor::color_of(self.ctx.state, id.number).filter(|_| !id.on_wall).map(Color::of)
    }

    fn states(&mut self, code: &str) -> Vec<i32> {
        let model = self.ctx.state.assets.peek(base_class(code)).and_then(|loaded| loaded.library.furni.as_ref());
        model.map(FurniModel::states).unwrap_or_default()
    }

    fn carry_like(&mut self, look: FurniLook) {
        let FurniLook { direction, state, color } = look;
        self.ctx.state.furni.carried_like = Some(CarriedLike::asked(direction.map(degrees), state, color.map(Color::number)));
    }

    fn fits(&mut self, code: &str, tile: Tile, direction: Direction) -> bool {
        let state = &*self.ctx.state;
        let (Some(Footprint { size, is_stacking_tile }), Some(view)) = (footprint_of(state, code), state.room.as_ref()) else {
            return false;
        };
        view.validate_location((tile.x, tile.y), oriented(size, degrees(direction)), (0, 0), (0, 0), is_stacking_tile)
    }

    fn carry_anywhere(&mut self) {
        self.kept.loans.reach(self.ctx, Reach::Anywhere);
    }

    fn carry_where_it_fits(&mut self) {
        self.kept.loans.reach(self.ctx, Reach::WhereItFits);
    }

    fn carried_spot(&mut self) -> Option<CarriedSpot> {
        let state = &*self.ctx.state;
        let (shown, class) = match (&state.furni.placing, &state.furni.moving) {
            (Some(placing), _) => {
                let kind = state.placing.and_then(Placement::insert).filter(|insert| !insert.wall)?;
                (placing, class_of(state.boot.as_ref()?.gamedata.furnidata.floor(kind.type_id)?, false))
            }
            (None, Some(moving)) => (moving, furni_of(state, moving.id.into())?.class),
            (None, None) => return None,
        };
        let height = state.furni.carried_at.unwrap_or(shown.location.z) as f32;
        let tile = Tile { x: shown.location.x.trunc() as i32, y: shown.location.y.trunc() as i32 };
        shown.valid.then(|| CarriedSpot { class, tile, direction: Direction::of_degrees(shown.direction), height, fits: shown.fits })
    }

    fn set_stack_height(&mut self, id: FurniId, height: f32) {
        let state = &*self.ctx.state;
        let class = state.furni.floor.get(&id.number).map(|furni| &*furni.class);
        let is_tile = class.and_then(|class| footprint_of(state, class)).is_some_and(|footprint| footprint.is_stacking_tile);
        let may_change = actions::controls_room(state) || actions::is_owner(state, id.number);
        if !id.on_wall && is_tile && may_change && height.is_finite() {
            let centimeters = (height.clamp(0.0, HIGHEST_STACK) * CENTIMETERS).round() as i32;
            self.ctx.post(&messages::SetCustomStackingHeight { furni_id: id.number, centimeters, multi_walk: None });
        }
    }

    fn recolor(&mut self, id: FurniId, color: Color) {
        if !id.on_wall {
            recolor::paint(self.ctx, id.number, recolor::Scope::OnlyThisOne, color.number());
        }
    }

    fn recolor_alike(&mut self, id: FurniId, alike: Alike, color: Color) {
        let scope = match alike {
            Alike::Color => recolor::Scope::SameColor,
            Alike::Kind => recolor::Scope::SameKind,
            Alike::KindAndColor => recolor::Scope::SameKindAndColor,
            _ => recolor::Scope::OnlyThisOne,
        };
        if !id.on_wall {
            recolor::paint(self.ctx, id.number, scope, color.number());
        }
    }

    fn move_to(&mut self, id: FurniId, tile: Tile, direction: Direction) {
        let state = &*self.ctx.state;
        if id.on_wall || !state.may_modify_objects() || !actions::can_manipulate(state, object_of(id)) {
            return;
        }
        let (Some(furni), Some(view)) = (state.furni.floor.get(&id.number), &state.room) else { return };
        let place = (tile.x, tile.y);
        let turned = match actions::model_of(state, id.number) {
            Some(model) => {
                let dragged = FurniMove::start(id.number, furni.motion.position(), degrees(direction), model);
                let target = dragged.target(view, Some(place));
                target.valid.then_some(target.direction)
            }
            None => footprint_of(state, &furni.class).and_then(|Footprint { size, is_stacking_tile }| {
                let size = oriented(size, degrees(direction));
                let from = (furni.object.x, furni.object.y);
                view.validate_location(place, size, from, size, is_stacking_tile).then_some(degrees(direction))
            }),
        };
        if let Some(turned) = turned {
            self.ctx.send("MoveObject", |w| {
                w.int(id.number).int(tile.x).int(tile.y).int(turned.rem_euclid(FULL_TURN) / EIGHTH);
            });
        }
    }

    fn turn(&mut self, id: FurniId) {
        if !id.on_wall && actions::can_manipulate(self.ctx.state, object_of(id)) {
            actions::rotate(self.ctx, id.number);
        }
    }

    fn pick_up(&mut self, id: FurniId) {
        if furni_of(self.ctx.state, id).is_some() && actions::can_manipulate(self.ctx.state, object_of(id)) {
            actions::pickup(self.ctx, object_of(id));
        }
    }

    fn spot(&mut self, id: FurniId) -> Option<FurniSpot> {
        let state = &*self.ctx.state;
        if !id.on_wall {
            return furni_of(state, id)?.tile.map(FurniSpot::Floor);
        }
        let item = state.furni.wall.get(&id.number)?;
        state.room.as_ref()?.spot_of(&item.location).map(|spot| FurniSpot::Wall(spot_told(spot)))
    }

    fn move_on_wall(&mut self, id: FurniId, spot: WallSpot) {
        let state = &*self.ctx.state;
        let is_there = id.on_wall && state.furni.wall.contains_key(&id.number);
        if is_there && state.may_modify_objects() && actions::can_manipulate(state, object_of(id)) {
            actions::move_on_wall(self.ctx, id.number, spot_asked(spot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_says_who_took_it() {
        let source = PhotoSource { image_base: Some("https://photos.example/".into()), ..PhotoSource::default() };
        let read = |data: &str| photo_of(&source, data, PhotoKind::Poster);
        let photo = read(r#"{"w":"a1","n":"Pip","s":7,"t":1700000000000,"m":"The beach"}"#).expect("a photo");
        assert_eq!((photo.author.as_str(), photo.author_id, photo.text.as_str()), ("Pip", 7, "The beach"));
        assert_eq!((photo.taken.map(|date| date.year), photo.address.as_deref()), (Some(2023), Some("https://photos.example/a1.png")));
        assert_eq!(read(r#"{"id":"abc"}"#), None);
    }
}
