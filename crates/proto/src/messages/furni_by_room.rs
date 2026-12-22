use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetFurniByRoomInventory;

impl Outgoing for GetFurniByRoomInventory {
    const NAME: &'static str = "GetFurniByRoomInventory";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickUpAllItemsFromRoom(pub i32);

impl Outgoing for PickUpAllItemsFromRoom {
    const NAME: &'static str = "PickUpAllItemsFromRoom";
    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FurniRoom {
    pub room_id: i32,
    pub room_name: String,
    pub owner_name: String,
    pub door_mode: i32,
    pub furni_count: i32,
}

impl FurniRoom {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, room_name: r.string()?, owner_name: r.string()?, door_mode: r.int()?, furni_count: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.room_name).str(&self.owner_name).int(self.door_mode).int(self.furni_count);
    }
}

pub fn parse_furni_rooms(r: &mut Reader) -> WireResult<Vec<FurniRoom>> {
    let count = r.int()?;
    (0..count).map(|_| FurniRoom::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickUpAllResult {
    pub room_id: i32,
    pub success: bool,
}

impl PickUpAllResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, success: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).bool(self.success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_and_the_pick_up_answer_are_read_in_order() {
        let rooms = vec![
            FurniRoom { room_id: 11, room_name: "Loft".into(), owner_name: "Alma".into(), door_mode: 0, furni_count: 42 },
            FurniRoom { room_id: 12, room_name: "Attic".into(), owner_name: "Nico".into(), door_mode: 6, furni_count: 3 },
        ];
        let answer = PickUpAllResult { room_id: 11, success: true };
        let mut data = Vec::new();
        let mut w = Writer::begin(&mut data, 0);
        w.int(2);
        rooms.iter().for_each(|room| room.write(&mut w));
        answer.write(&mut w);
        w.finish();
        let mut r = Reader::new(&data[6..]);
        assert_eq!(parse_furni_rooms(&mut r).unwrap(), rooms);
        assert_eq!(PickUpAllResult::parse(&mut r).unwrap(), answer);
        assert_eq!(r.remaining(), 0);
    }
}
