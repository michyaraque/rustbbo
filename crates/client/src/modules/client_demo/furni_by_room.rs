use proto::messages::{FurniRoom, PickUpAllResult};
use proto::wire::Reader;

use super::room::Sink;

const HANDLED: [&str; 2] = ["GetFurniByRoomInventory", "PickUpAllItemsFromRoom"];
const OPEN: i32 = 0;
const FROZEN: i32 = 6;
const MORE_ROOMS: i32 = 9;
const ROOMS: [(i32, &str, &str, i32, i32); 5] = [
    (1, "Demo room", "Demo", OPEN, 42),
    (2, "Rooftop lounge", "Alma", OPEN, 128),
    (3, "Pixel cafe", "Nico", OPEN, 7),
    (5, "Dance floor", "Alma", OPEN, 1),
    (90, "Closed for winter", "Demo", FROZEN, 13),
];

#[derive(Default)]
pub struct DemoFurniRooms {
    emptied: Vec<i32>,
}

impl DemoFurniRooms {
    pub fn handles(name: &str) -> bool {
        HANDLED.contains(&name)
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        if name == "GetFurniByRoomInventory" {
            return self.send_rooms(out);
        }
        let room_id = r.int().unwrap_or(0);
        self.emptied.push(room_id);
        out.send("PickUpAllItemsFromRoomResult", |w| PickUpAllResult { room_id, success: true }.write(w))
    }

    fn send_rooms(&self, out: &mut impl Sink) -> Result<(), String> {
        let named = ROOMS.map(|(room_id, name, owner, door_mode, furni_count)| FurniRoom {
            room_id,
            room_name: name.into(),
            owner_name: owner.into(),
            door_mode,
            furni_count,
        });
        let more = (0..MORE_ROOMS).map(|index| FurniRoom {
            room_id: 100 + index,
            room_name: format!("Storage {}", index + 1),
            owner_name: "Demo".into(),
            door_mode: OPEN,
            furni_count: 2,
        });
        let rooms: Vec<FurniRoom> = named.into_iter().chain(more).filter(|room| !self.emptied.contains(&room.room_id)).collect();
        out.send("FurniByRoomInventory", |w| {
            w.int(rooms.len() as i32);
            rooms.iter().for_each(|room| room.write(w));
        })
    }
}
