use plugins::events::{EnterRoom, Event, EventKind, MoveFurni, PickUpFurni, RoomChange, RoomPart, RoomShowStart, Turn, Walk, WiredClick};
use plugins::objects::Tile;
use plugins::room::{Direction, FurniId};
use proto::messages::SpecialRoomEffect;
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::host::State;
use crate::modules::client_plugins::desk::show_of;
use crate::modules::client_plugins::desk::things::furni_of;
use crate::modules::client_plugins::people;

const WALL: i32 = 1;

pub const SENT: &[Translation] = &[
    Translation { name: "MoveAvatar", kind: EventKind::Walk, read: read_step, write: write_step },
    Translation { name: "LookTo", kind: EventKind::Turn, read: read_turn, write: write_turn },
    Translation { name: "DragRotateAvatar", kind: EventKind::Turn, read: read_turn, write: write_turn },
    Translation { name: "OpenFlatConnection", kind: EventKind::EnterRoom, read: read_entry, write: write_entry },
    Translation { name: "MoveObject", kind: EventKind::MoveFurni, read: read_move, write: write_move },
    Translation::told("PickupObject", EventKind::PickUpFurni, read_pick_up),
    Translation::told("ClickCharacter", EventKind::WiredClick, read_wired_click),
];

pub const RECEIVED: &[Translation] = &[
    changes("RoomProperty", read_property),
    changes("RoomVisualizationSettings", |state, _| part(state, RoomPart::Thickness)),
    changes("FloorHeightMap", |state, _| part(state, RoomPart::Shape)),
    changes("AreaHide", |state, _| part(state, RoomPart::HiddenArea)),
    Translation::told("SpecialRoomEffect", EventKind::RoomShow, read_show),
    changes("RoomInfoUpdated", |state, _| part(state, RoomPart::Settings)),
];

const fn changes(name: &'static str, read: fn(&State, &[u8]) -> Option<Event>) -> Translation {
    Translation::told(name, EventKind::RoomChange, read)
}

fn part(state: &State, part: RoomPart) -> Option<Event> {
    let is_inside = state.room.as_ref().is_some_and(|view| view.is_ready());
    is_inside.then(|| RoomChange::new(part).into())
}

fn read_show(_: &State, body: &[u8]) -> Option<Event> {
    let effect = SpecialRoomEffect::parse(&mut Reader::new(body)).ok()??;
    show_of(effect).map(|show| RoomShowStart::new(show).into())
}

fn read_property(state: &State, body: &[u8]) -> Option<Event> {
    let changed = match &*Reader::new(body).str().ok()? {
        "floor" => RoomPart::Floor,
        "wallpaper" => RoomPart::Walls,
        "landscape" => RoomPart::Landscape,
        _ => return None,
    };
    part(state, changed)
}

fn read_step(_: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    Some(Walk::new((r.int().ok()?, r.int().ok()?)).into())
}

fn write_step(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::Walk(step) = event else { return None };
    Some(body_of(|w| {
        w.int(step.tile.x).int(step.tile.y);
    }))
}

fn read_turn(_: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    Some(Turn::new(Tile { x: r.int().ok()?, y: r.int().ok()? }).into())
}

fn write_turn(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::Turn(Turn { tile, .. }) = event else { return None };
    Some(body_of(|w| {
        w.int(tile.x).int(tile.y);
    }))
}

fn read_entry(_: &State, body: &[u8]) -> Option<Event> {
    Some(EnterRoom::new(Reader::new(body).int().ok()?).into())
}

pub fn write_entry(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::EnterRoom(entry) = event else { return None };
    let mut r = Reader::new(body);
    r.int().ok()?;
    let rest = r.rest();
    Some(body_of(|w| {
        w.int(entry.id).raw(rest);
    }))
}

fn read_move(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let number = r.int().ok()?;
    let mut furni = furni_of(state, FurniId { number, on_wall: false })?;
    if let Some(before) = state.furni.confirmed.filter(|before| before.id == number) {
        furni.tile = Some(Tile { x: before.origin.x as i32, y: before.origin.y as i32 });
        furni.direction = Direction::of_degrees(before.direction);
    }
    let tile = Tile { x: r.int().ok()?, y: r.int().ok()? };
    let direction = usize::try_from(r.int().ok()?).ok().and_then(|direction| Direction::ALL.get(direction)).copied()?;
    Some(MoveFurni::new(furni, tile, direction).into())
}

fn write_move(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::MoveFurni(MoveFurni { furni, tile, direction, .. }) = event else { return None };
    Some(body_of(|w| {
        w.int(furni.id.number).int(tile.x).int(tile.y).int(*direction as i32);
    }))
}

fn read_pick_up(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let on_wall = r.int().ok()? == WALL;
    Some(PickUpFurni::new(furni_of(state, FurniId { number: r.int().ok()?, on_wall })?).into())
}

fn read_wired_click(state: &State, body: &[u8]) -> Option<Event> {
    let index = Reader::new(body).int().ok().filter(|_| state.wired_environment.has_click_user_wired)?;
    Some(WiredClick::new(people::user_of(state, index)).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_step_is_sent_changed() {
        let sent = write_step(&[], &Walk::new((5, 4)).into()).expect("a step");
        assert_eq!(sent, [0, 0, 0, 5, 0, 0, 0, 4]);
    }

    #[test]
    fn another_room_keeps_the_rest_of_the_message() {
        let write = |id| {
            body_of(|w| {
                w.int(id).str("secret").int(-1);
            })
        };
        assert_eq!(write_entry(&write(4), &EnterRoom::new(9).into()), Some(write(9)));
    }

    #[test]
    fn a_turn_looks_at_a_tile() {
        let body = body_of(|w| {
            w.int(3).int(8);
        });
        let engine = crate::engine::Engine::new(Default::default(), |_| {});
        let turn = read_turn(&engine.state, &body).expect("a turn");
        assert_eq!(turn, Turn::new(Tile { x: 3, y: 8 }).into());
        assert_eq!(write_turn(&[], &turn), Some(body));
    }
}
