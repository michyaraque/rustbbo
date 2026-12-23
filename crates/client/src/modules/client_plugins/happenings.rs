use plugins::events::{
    Arrived, Event as Heard, EventKind, FurniAdded, FurniChanged, FurniMoved, FurniRemoved, RoomEntered, RoomLeft, SnowWarChange,
};
use plugins::objects::Tile;
use plugins::room::{Direction, FurniId};
use proto::messages::{
    DiceValue, FloorObject, ItemDataUpdate, ItemRemoveMultiple, OneWayDoorStatus, SlideObjectBundle, WallItem, parse_object_data_update,
    parse_object_remove, parse_wired_movements,
};
use proto::wire::{Reader, WireResult};

use super::audience::Audience;
use super::desk::things::{furni_of, room_of};
use super::desk::{snow_war_of, tile_of};
use crate::host::State;
use crate::modules::game_avatar::{POSTURE_WALK, own_unit};

const LONGEST_WAIT_FOR_A_NAME: f64 = 3.0;

#[derive(Debug, Clone, PartialEq)]
enum Happening {
    Added(FurniId),
    Changed(FurniId),
    Moved { id: FurniId, from: Option<Tile>, to: Option<Tile> },
    Removed(FurniRemoved),
}

impl Happening {
    fn told(self, state: &State) -> Option<Heard> {
        Some(match self {
            Self::Added(id) => FurniAdded { furni: furni_of(state, id)? }.into(),
            Self::Changed(id) => FurniChanged { furni: furni_of(state, id)? }.into(),
            Self::Moved { id, from, to } => {
                let mut furni = furni_of(state, id)?;
                furni.tile = to.or(furni.tile);
                FurniMoved { furni, from }.into()
            }
            Self::Removed(removed) => removed.into(),
        })
    }
}

fn floor(number: i32) -> FurniId {
    FurniId { number, on_wall: false }
}

fn wall(number: i32) -> FurniId {
    FurniId { number, on_wall: true }
}

fn tile((x, y): (i32, i32)) -> Tile {
    Tile { x, y }
}

// Read before the client applies the packet: the furni still is where it was.
fn furni_changes(state: &State, name: &str, r: &mut Reader) -> WireResult<Vec<Happening>> {
    let removed = |id| furni_of(state, id).map(|furni| Happening::Removed(FurniRemoved { furni }));
    Ok(match name {
        "ObjectAdd" => vec![Happening::Added(floor(FloorObject::parse_added(r)?.id))],
        "ItemAdd" => vec![Happening::Added(wall(WallItem::parse_added(r)?.id))],
        "ObjectUpdate" => {
            let object = FloorObject::parse(r)?;
            let Some(old) = furni_of(state, floor(object.id)) else { return Ok(Vec::new()) };
            let (from, to) = (old.tile, Some(Tile { x: object.x, y: object.y }));
            let has_moved = from != to || old.direction != Direction::of_degrees(object.direction) || old.height != object.z as f32;
            let moved = has_moved.then_some(Happening::Moved { id: old.id, from, to });
            let changed = (old.state != object.data.state_number()).then_some(Happening::Changed(old.id));
            moved.into_iter().chain(changed).collect()
        }
        "ItemUpdate" => {
            let item = WallItem::parse(r)?;
            let id = wall(item.id);
            let has_new_state = state.furni.wall.get(&item.id).is_some_and(|old| old.data != item.data);
            vec![if has_new_state { Happening::Changed(id) } else { Happening::Moved { id, from: None, to: None } }]
        }
        "SlideObjectBundle" => {
            let slides = SlideObjectBundle::parse(r)?.objects;
            let moved =
                |((from_x, from_y, _), (to_x, to_y, _)): ((i32, i32, f64), (i32, i32, f64))| (tile((from_x, from_y)), tile((to_x, to_y)));
            slides
                .iter()
                .map(|slide| {
                    let (from, to) = moved((slide.source, slide.target));
                    Happening::Moved { id: floor(slide.id), from: Some(from), to: Some(to) }
                })
                .collect()
        }
        "WiredMovements" => {
            let moves = parse_wired_movements(r)?;
            let on_floor = moves.furni_moves.iter().map(|moved| {
                let at = |x: f32, y: f32| Some(Tile { x: x.round() as i32, y: y.round() as i32 });
                let (from, to) = (at(moved.source.x as f32, moved.source.y as f32), at(moved.target.x as f32, moved.target.y as f32));
                Happening::Moved { id: floor(moved.furni_id), from, to }
            });
            on_floor
                .chain(moves.wall_item_moves.iter().map(|moved| Happening::Moved { id: wall(moved.item_id), from: None, to: None }))
                .collect()
        }
        "ObjectDataUpdate" => vec![Happening::Changed(floor(parse_object_data_update(r)?.0))],
        "DiceValue" => vec![Happening::Changed(floor(DiceValue::parse(r)?.id))],
        "OneWayDoorStatus" => vec![Happening::Changed(floor(OneWayDoorStatus::parse(r)?.id))],
        "ObjectsDataUpdate" => {
            let count = r.int()?.max(0);
            (0..count).map(|_| parse_id_and_data(r)).collect::<WireResult<_>>()?
        }
        "ItemStateUpdate" => vec![Happening::Changed(wall(r.int()?))],
        "ItemDataUpdate" => vec![Happening::Changed(wall(ItemDataUpdate::parse(r)?.id))],
        "ItemsStateUpdate" => {
            let count = r.int()?.max(0);
            let one = |r: &mut Reader| {
                let id = r.int()?;
                r.str()?;
                Ok(Happening::Changed(wall(id)))
            };
            (0..count).map(|_| one(r)).collect::<WireResult<_>>()?
        }
        "ObjectRemove" => removed(floor(parse_object_remove(r)?)).into_iter().collect(),
        "ItemRemove" => removed(wall(parse_object_remove(r)?)).into_iter().collect(),
        "ObjectRemoveMultiple" => {
            let count = r.int()?.max(0);
            let ids: Vec<i32> = (0..count).map(|_| r.int()).collect::<WireResult<_>>()?;
            ids.into_iter().filter_map(|id| removed(floor(id))).collect()
        }
        "ItemRemoveMultiple" => ItemRemoveMultiple::parse(r)?.ids.into_iter().filter_map(|id| removed(wall(id))).collect(),
        _ => Vec::new(),
    })
}

fn parse_id_and_data(r: &mut Reader) -> WireResult<Happening> {
    let id = r.int()?;
    proto::messages::StuffData::parse(r)?;
    Ok(Happening::Changed(floor(id)))
}

const FURNI_KINDS: [EventKind; 4] = [EventKind::FurniAdded, EventKind::FurniChanged, EventKind::FurniMoved, EventKind::FurniRemoved];

#[derive(Default)]
pub struct Happenings {
    waiting: Vec<Happening>,
    room: Option<i32>,
    unnamed_since: Option<f64>,
    is_walking: bool,
    snow_war: Option<plugins::api::SnowWarMatch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomTurn {
    Same,
    Other,
}

impl Happenings {
    pub fn received(&mut self, state: &State, name: &str, body: &[u8], audience: &Audience) {
        if FURNI_KINDS.into_iter().any(|kind| audience.hears(kind)) {
            match furni_changes(state, name, &mut Reader::new(body)) {
                Ok(changes) => self.waiting.extend(changes),
                Err(e) => log::debug!("{name}: {e}"),
            }
        }
    }

    pub fn follow_room(&mut self, state: &State, now: f64, told: &mut Vec<Heard>) -> RoomTurn {
        let room = state.room.as_ref().map(|view| view.room_id);
        let turn = if room == self.room { RoomTurn::Same } else { RoomTurn::Other };
        if turn == RoomTurn::Other {
            self.waiting.clear();
            told.extend(self.room.map(|id| RoomLeft { id }.into()));
            self.room = room;
            self.unnamed_since = room.map(|_| now);
        }
        let is_known = |view: &crate::modules::game_room::RoomView| view.is_ready() && view.details.is_some();
        if let (Some(since), Some(view)) = (self.unnamed_since, &state.room)
            && (is_known(view) || now - since > LONGEST_WAIT_FOR_A_NAME)
        {
            self.unnamed_since = None;
            told.extend(room_of(state).map(|room| RoomEntered { room, was_here: false }.into()));
        }
        turn
    }

    /// The room where the player already is, for a plugin that has just started.
    pub fn entered(&self, state: &State) -> Option<Heard> {
        let is_told = self.room.is_some() && self.unnamed_since.is_none();
        room_of(state).filter(|_| is_told).map(|room| RoomEntered { room, was_here: true }.into())
    }

    pub fn furni(&mut self, state: &State) -> Vec<Heard> {
        self.waiting.drain(..).filter_map(|happening| happening.told(state)).collect()
    }

    pub fn watch(&mut self, state: &State, told: &mut Vec<Heard>, audience: &Audience) {
        if audience.hears(EventKind::Arrived) {
            let me = own_unit(state).and_then(|index| state.units.get(index));
            let is_walking = me.is_some_and(|unit| unit.posture.as_deref() == Some(POSTURE_WALK));
            if std::mem::replace(&mut self.is_walking, is_walking) && !is_walking {
                told.extend(me.map(|unit| Arrived { tile: tile_of(unit) }.into()));
            }
        }
        if audience.hears(EventKind::SnowWar) {
            let now = snow_war_of(state);
            if std::mem::replace(&mut self.snow_war, now) != now {
                told.push(SnowWarChange { now }.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str, write: impl FnOnce(&mut proto::wire::Writer)) -> Vec<Happening> {
        let body = super::super::translate::body_of(write);
        let engine = crate::engine::Engine::new(Default::default(), |_| {});
        furni_changes(&engine.state, name, &mut Reader::new(&body)).expect("a packet")
    }

    #[test]
    fn a_slide_says_where_each_furni_was_and_goes() {
        let found = read("SlideObjectBundle", |w| {
            w.int(3).int(4).int(4).int(4).int(1).int(9).str("0.0").str("0.5").int(77);
        });
        let (from, to) = (Some(Tile { x: 3, y: 4 }), Some(Tile { x: 4, y: 4 }));
        assert_eq!(found, [Happening::Moved { id: floor(9), from, to }]);
    }

    #[test]
    fn every_state_of_a_group_is_a_change() {
        let found = read("ItemsStateUpdate", |w| {
            w.int(2).int(5).str("1").int(6).str("0");
        });
        assert_eq!(found, [5, 6].map(|id| Happening::Changed(wall(id))));
        assert_eq!(read("Chat", |_| {}), []);
    }
}
