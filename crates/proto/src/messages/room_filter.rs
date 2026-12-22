use crate::messages::Outgoing;
use crate::wire::Writer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetCustomRoomFilter {
    pub room_id: i32,
}

impl Outgoing for GetCustomRoomFilter {
    const NAME: &'static str = "GetCustomRoomFilter";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomFilterEdit {
    Add,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRoomFilter {
    pub room_id: i32,
    pub edit: RoomFilterEdit,
    pub word: String,
}

impl Outgoing for UpdateRoomFilter {
    const NAME: &'static str = "UpdateRoomFilter";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).bool(self.edit == RoomFilterEdit::Add).str(&self.word);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Reader;

    #[test]
    fn words_are_added_with_true_and_removed_with_false() {
        for (edit, flag) in [(RoomFilterEdit::Add, true), (RoomFilterEdit::Remove, false)] {
            let mut bytes = Vec::new();
            let mut w = Writer::begin(&mut bytes, 1);
            UpdateRoomFilter { room_id: 3, edit, word: "plum".into() }.write(&mut w);
            w.finish();
            let mut r = Reader::new(&bytes[6..]);
            assert_eq!((r.int().unwrap(), r.bool().unwrap(), r.string().unwrap().as_str()), (3, flag, "plum"));
        }
    }
}
