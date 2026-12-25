use glam::{DVec2, DVec3};
use proto::messages::UnitKind;
use room::scene::WallItemSize;

use super::Room;
use super::click::{self, Operation, Surface};
use super::tile_cursor::TileCursor;
use crate::engine::options::Switch;
use crate::engine::pick::{Hit, Target};
use crate::host::{Ctx, Placement, State};
use crate::modules::game_furni::actions;
use crate::scene::placement::insert_class;

const ROOM_CONTROLLER: i32 = 1;
const BUTTON_LOGICS: [&str; 30] = [
    "furniture_area_hide",
    "furniture_background_color",
    "furniture_cuckoo_clock",
    "furniture_custom_stack_height",
    "furniture_effectbox",
    "furniture_es",
    "furniture_external_image_wallitem",
    "furniture_floor_hole",
    "furniture_group_forum_terminal",
    "furniture_guild_customized",
    "furniture_hween_lovelock",
    "furniture_jukebox",
    "furniture_lovelock",
    "furniture_monsterplant_seed",
    "furniture_multiheight",
    "furniture_multistate",
    "furniture_mysterybox",
    "furniture_mysterytrophy",
    "furniture_present",
    "furniture_purchasable_clothing",
    "furniture_pushable",
    "furniture_random_teleport",
    "furniture_recolorable",
    "furniture_sound_machine",
    "furniture_soundblock",
    "furniture_vote_counter",
    "furniture_vote_majority",
    "furniture_welcome_gift",
    "furniture_wildwest_wanted",
    "furniture_window",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gesture {
    Hover,
    Click,
}

impl Room {
    pub(super) fn hover(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let (lx, ly) = ctx.state.screen.room_point(x, y);
        let local = DVec2::new(lx, ly);
        let floor = ctx.state.room.as_ref().and_then(|v| v.pick_floor(local));
        self.hover = floor.map(|(tx, ty, _)| (tx, ty));
        if let Some(tile) = self.hover {
            ctx.state.area_selection.mouse_move(tile);
        }
        let surface = match object_at(ctx.state, x, y, Gesture::Hover) {
            Some(Target::Furni(id)) if !ctx.state.area_selection.look_through() => {
                let z = ctx.state.furni.floor.get(&id).map_or(0.0, |f| f.motion.position().z);
                active_surface(ctx.state, id, local).map(|s| TileCursor { location: DVec3::new(s.x, s.y, z), height: s.z })
            }
            _ => None,
        };
        self.tile_cursor = surface.or_else(|| {
            floor.map(|(tx, ty, tz)| TileCursor { location: DVec3::new(tx as f64, ty as f64, (tz + 0.499).trunc()), height: 0.0 })
        });
        let size = placed_wall_item(ctx.state);
        ctx.state.hover_wall = size.and_then(|size| ctx.state.room.as_ref()?.wall_item_spot(local, size));
    }
}

fn placed_wall_item(state: &State) -> Option<WallItemSize> {
    let class = match state.placing? {
        Placement::MoveWall(id) => &*state.furni.wall.get(&id)?.class,
        placement => {
            placement.insert().filter(|insert| insert.wall)?;
            insert_class(state)?
        }
    };
    let library = state.assets.peek(assets::gamedata::base_class(class));
    let model = library.and_then(|loaded| loaded.library.furni.as_ref());
    Some(model.map_or_else(WallItemSize::default, |model| {
        let [width, _, height] = model.dimensions.map(f64::from);
        WallItemSize { width, height, center: f64::from(model.center_z) }
    }))
}

pub fn hit_at(state: &State, x: f32, y: f32) -> Option<&Hit> {
    let (px, py) = state.screen.unzoom(x, y);
    let masks = state.assets.masks.as_ref()?;
    state.hits.first(|h| masks.test(h, px, py) && state.clickable(h.target))
}

pub fn picked_at(state: &State, x: f32, y: f32) -> Option<Target> {
    hit_at(state, x, y).map(|h| h.target)
}

pub(super) fn operation(placing: Option<Placement>) -> Operation {
    match placing {
        Some(Placement::Move(_) | Placement::MoveWall(_) | Placement::MoveUnit(_)) => Operation::Move,
        Some(_) => Operation::Place,
        None => Operation::Idle,
    }
}

pub(super) fn object_at(state: &State, x: f32, y: f32, gesture: Gesture) -> Option<Target> {
    let (px, py) = state.screen.unzoom(x, y);
    let masks = state.assets.masks.as_ref()?;
    let op = operation(state.placing);
    let users_through = gesture == Gesture::Click
        && state.modifiers.none()
        && state.is_on(Switch::ClickThrough)
        && op == Operation::Idle
        && !state.is_playing_game();
    let reachable = |target| match target {
        Target::Unit(index) => {
            let is_let_through = users_through && !state.dressing.stops_clicks(target);
            op == Operation::Idle && !(is_let_through && state.units.get(index).is_some_and(|u| u.info.kind == UnitKind::User))
        }
        _ => true,
    };
    state.hits.first(|h| masks.test(h, px, py) && state.clickable(h.target) && reachable(h.target)).map(|h| h.target)
}

pub(super) fn active_surface(state: &State, id: i32, local: DVec2) -> Option<DVec3> {
    let view = state.room.as_ref()?;
    let f = state.furni.floor.get(&id)?;
    let kind = state.boot.as_ref()?.gamedata.furnidata.floor(f.object.type_id)?;
    if !(kind.canstandon || kind.cansiton || kind.canlayon) {
        return None;
    }
    let model = state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()?;
    let location = f.motion.position();
    let (sx, sy, _) = view.screen(location)?;
    let surface = Surface {
        location,
        size: (model.dimensions[0] as i32, model.dimensions[1] as i32),
        height: f.object.size_z,
        direction: f.object.direction,
        can_sit: kind.cansiton,
    };
    click::active_surface(surface, view.geometry.scale(), (local.x - sx, local.y - sy))
}

pub(super) fn pointer_wanted(state: &State) -> bool {
    let (x, y) = state.ui.mouse;
    let controls = state.controller_level() >= ROOM_CONTROLLER;
    match picked_at(state, x as f32, y as f32) {
        Some(Target::Unit(index)) => state.units.get(index).is_some_and(|unit| unit.info.kind != UnitKind::Pet),
        Some(Target::Furni(id)) => controls && actions::logic_of(state, id).is_some_and(is_button),
        Some(Target::WallItem(id)) => controls && actions::wall_logic_of(state, id).is_some_and(is_button),
        None => false,
    }
}

fn is_button(logic: &str) -> bool {
    BUTTON_LOGICS.contains(&logic)
}
