use assets::gamedata::{FurniType, Gamedata, color_index};
use glam::DVec2;
use plugins::api::RoomRights;
use plugins::color::Color;
use plugins::objects::Tile;
use plugins::room::{Bot, Direction, Furni, FurniClass, FurniId, Held, Pet, RoomInfo, Target};
use proto::messages::UnitKind;

use crate::engine::pick;
use crate::host::{Modifiers, State};
use crate::modules::client_plugins::people;
use crate::modules::game_room::picked_at;

/// The degrees between two directions.
pub const EIGHTH: i32 = 45;
const NO_COLOR: usize = 0;
const POSTER: &str = "poster";

pub fn class_of(kind: &FurniType, on_wall: bool) -> FurniClass {
    let colors = match usize::from(color_index(&kind.classname)) {
        NO_COLOR => Vec::new(),
        _ => kind.colors.iter().map(|&color| Color::of(color)).collect(),
    };
    FurniClass {
        code: kind.classname.to_string(),
        name: kind.name.to_string(),
        on_wall,
        width: kind.xdim,
        length: kind.ydim,
        can_sit: kind.cansiton,
        can_lie: kind.canlayon,
        can_walk: kind.canstandon,
        colors,
    }
}

/// The kind of furni with this code or, when there is none, the first one with this name, in capitals or not. Its flag says whether
/// it hangs on the wall.
pub fn kind_named<'g>(gamedata: &'g Gamedata, name: &str, is_wanted: impl Fn(&FurniType) -> bool) -> Option<(&'g FurniType, bool)> {
    let wanted = name.to_lowercase();
    let kinds = || gamedata.furnidata.types().filter(|(kind, _)| is_wanted(kind));
    let named = || kinds().filter(|(kind, _)| kind.name.to_lowercase() == wanted).min_by_key(|(kind, _)| kind.id);
    kinds().find(|(kind, _)| kind.classname.eq_ignore_ascii_case(name)).or_else(named)
}

/// How many degrees something that looks there is turned, as the hotel counts them.
pub fn degrees(direction: Direction) -> i32 {
    direction as i32 * EIGHTH
}

/// The code of the poster with this number.
pub fn poster_code(number: i32) -> String {
    format!("{POSTER}{number}")
}

/// All the posters are of one kind that has no name: the name is of what each one shows, which its code says.
pub fn poster(gamedata: &Gamedata, code: &str) -> Option<FurniClass> {
    let number: i32 = code.strip_prefix(POSTER)?.parse().ok()?;
    let name = gamedata.texts.get(&format!("poster_{number}_name")).unwrap_or_default();
    let kind = gamedata.furnidata.find_wall(POSTER)?;
    Some(FurniClass { code: code.to_owned(), name, ..class_of(kind, true) })
}

/// The kind with a number. `code` is the one of the poster, or of a kind that is not known.
pub fn class_with_type(state: &State, type_id: i32, on_wall: bool, code: &str) -> FurniClass {
    let gamedata = state.boot.as_ref().map(|boot| &boot.gamedata);
    let known = gamedata.and_then(|data| Some((data, if on_wall { data.furnidata.wall(type_id) } else { data.furnidata.floor(type_id) }?)));
    let Some((gamedata, kind)) = known else {
        return FurniClass { code: code.to_owned(), on_wall, width: 1, length: 1, ..FurniClass::default() };
    };
    let shown = if on_wall && &*kind.classname == POSTER { poster(gamedata, code) } else { None };
    shown.unwrap_or_else(|| class_of(kind, on_wall))
}

pub fn furni_of(state: &State, id: FurniId) -> Option<Furni> {
    if id.on_wall {
        let item = state.furni.wall.get(&id.number)?;
        return Some(Furni {
            id,
            class: class_with_type(state, item.type_id, true, &item.class),
            owner: item.owner_name.clone(),
            owner_id: item.owner_id,
            tile: None,
            height: 0.0,
            direction: Direction::of_degrees(item.direction),
            state: item.data.trim().parse().unwrap_or(0),
        });
    }
    let furni = state.furni.floor.get(&id.number)?;
    let object = &furni.object;
    let is_dragged = state.furni.moving.as_ref().is_some_and(|dragged| dragged.id == id.number);
    let at = furni.motion.position();
    let tile = if is_dragged { Tile { x: object.x, y: object.y } } else { Tile { x: at.x.round() as i32, y: at.y.round() as i32 } };
    Some(Furni {
        id,
        class: class_with_type(state, object.type_id, false, &furni.class),
        owner: object.owner_name.clone(),
        owner_id: object.owner_id,
        tile: Some(tile),
        height: object.z as f32,
        direction: Direction::of_degrees(object.direction),
        state: object.data.state_number(),
    })
}

pub fn furni_id(target: pick::Target) -> Option<FurniId> {
    match target {
        pick::Target::Furni(number) => Some(FurniId { number, on_wall: false }),
        pick::Target::WallItem(number) => Some(FurniId { number, on_wall: true }),
        pick::Target::Unit(_) => None,
    }
}

pub fn object_of(id: FurniId) -> pick::Target {
    if id.on_wall { pick::Target::WallItem(id.number) } else { pick::Target::Furni(id.number) }
}

pub fn bot_of(state: &State, index: i32) -> Option<Bot> {
    let info = &state.units.get(index).filter(|unit| matches!(unit.info.kind, UnitKind::Bot | UnitKind::RentableBot))?.info;
    Some(Bot { index, id: info.web_id, name: info.name.clone(), motto: info.motto.clone() })
}

pub fn pet_of(state: &State, index: i32) -> Option<Pet> {
    let info = &state.units.get(index).filter(|unit| unit.info.kind == UnitKind::Pet)?.info;
    let pet = info.pet.as_ref();
    Some(Pet {
        index,
        id: info.web_id,
        name: info.name.clone(),
        owner: pet.map(|pet| pet.owner_name.clone()).unwrap_or_default(),
        level: pet.map_or(0, |pet| pet.level),
    })
}

/// All those of the room that are of a kind, as they came in.
pub fn everybody<T>(state: &State, read: impl Fn(&State, i32) -> Option<T>) -> Vec<T> {
    let mut indexes: Vec<i32> = state.units.map.keys().copied().collect();
    indexes.sort_unstable();
    indexes.into_iter().filter_map(|index| read(state, index)).collect()
}

fn unit_target(state: &State, index: i32) -> Option<Target> {
    people::user_of(state, index)
        .map(Target::User)
        .or_else(|| bot_of(state, index).map(Target::Bot))
        .or_else(|| pet_of(state, index).map(Target::Pet))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Nothing,
    Window,
    Wall,
    Tile(i32, i32),
    Object(pick::Target),
}

pub fn under(state: &State, x: f32, y: f32) -> Under {
    if state.over_ui(x, y) {
        return Under::Window;
    }
    if let Some(target) = picked_at(state, x, y) {
        return Under::Object(target);
    }
    let (lx, ly) = state.screen.room_point(x, y);
    let local = DVec2::new(lx, ly);
    let Some(view) = state.room.as_ref() else { return Under::Nothing };
    match view.pick(local) {
        Some((x, y)) => Under::Tile(x, y),
        None if view.wall_spot(local).is_some() => Under::Wall,
        None => Under::Nothing,
    }
}

pub fn target_of(state: &State, under: Under) -> Target {
    match under {
        Under::Nothing => Target::Nothing,
        Under::Window => Target::Window,
        Under::Wall => Target::Wall,
        Under::Tile(x, y) => Target::Tile(Tile { x, y }),
        Under::Object(pick::Target::Unit(index)) => unit_target(state, index).unwrap_or(Target::Nothing),
        Under::Object(target) => furni_id(target).and_then(|id| furni_of(state, id)).map_or(Target::Nothing, Target::Furni),
    }
}

pub fn tile_at(state: &State, x: f32, y: f32) -> Option<Tile> {
    let (lx, ly) = state.screen.room_point(x, y);
    let view = state.room.as_ref().filter(|_| !state.over_ui(x, y))?;
    view.pick(DVec2::new(lx, ly)).map(|(x, y)| Tile { x, y })
}

pub fn held(modifiers: Modifiers) -> Held {
    let Modifiers { ctrl, shift, alt } = modifiers;
    Held { ctrl, alt, shift }
}

pub fn numbered_texts(state: &State, prefix: &str) -> Vec<(u32, String)> {
    let Some(boot) = &state.boot else { return Vec::new() };
    let named = boot.gamedata.texts.with_prefix(prefix);
    let mut found: Vec<(u32, String)> =
        named.filter_map(|(key, text)| Some((key.parse().ok()?, text.to_owned()))).filter(|(_, text)| !text.is_empty()).collect();
    found.sort_unstable();
    found
}

pub fn room_of(state: &State) -> Option<RoomInfo> {
    let view = state.room.as_ref()?;
    let details = view.details.as_deref();
    let (width, length) = view.size();
    Some(RoomInfo {
        id: view.room_id,
        name: details.map(|details| details.name.clone()).unwrap_or_default(),
        owner: details.map(|details| details.owner_name.clone()).unwrap_or_default(),
        description: details.map(|details| details.description.clone()).unwrap_or_default(),
        most_users: details.map_or(0, |details| details.max_users),
        score: details.map_or(0, |details| details.score),
        tags: details.map(|details| details.tags.clone()).unwrap_or_default(),
        rights: if view.rights.owner { RoomRights::Owner } else { people::rights(state.controller_level()) },
        width,
        length,
        door: view.door.map(|door| Tile { x: door.x as i32, y: door.y as i32 }),
    })
}
