use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanCreateRoom {
    pub result_code: i32,
    pub room_limit: i32,
}

impl CanCreateRoom {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result_code: r.int()?, room_limit: r.int()? })
    }

    pub fn is_allowed(self) -> bool {
        self.result_code == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanCreateRoomEvent {
    pub allowed: bool,
    pub error_code: i32,
}

impl CanCreateRoomEvent {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { allowed: r.bool()?, error_code: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertGlobalRoomId(pub String);

impl Outgoing for ConvertGlobalRoomId {
    const NAME: &'static str = "ConvertGlobalRoomId";

    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedRoomId {
    pub global_id: String,
    pub room_id: i32,
}

impl ConvertedRoomId {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { global_id: r.string()?, room_id: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateRoomCategoryAndTradeSettings {
    pub room_id: i32,
    pub category_id: i32,
    pub trade_mode: i32,
}

impl Outgoing for UpdateRoomCategoryAndTradeSettings {
    const NAME: &'static str = "UpdateRoomCategoryAndTradeSettings";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.category_id).int(self.trade_mode);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleStaffPick {
    pub room_id: i32,
    pub picked: bool,
}

impl Outgoing for ToggleStaffPick {
    const NAME: &'static str = "ToggleStaffPick";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).bool(self.picked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_zero_result_allows_another_room() {
        for (code, allowed) in [(0, true), (1, false)] {
            let mut bytes = Vec::new();
            let mut w = Writer::begin(&mut bytes, 1);
            w.int(code).int(25);
            w.finish();
            let result = CanCreateRoom::parse(&mut Reader::new(&bytes[6..])).unwrap();
            assert_eq!((result.is_allowed(), result.room_limit), (allowed, 25));
        }
    }

    #[test]
    fn the_category_goes_between_the_room_and_the_trade_mode() {
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 1);
        UpdateRoomCategoryAndTradeSettings { room_id: 3, category_id: 14, trade_mode: 2 }.write(&mut w);
        w.finish();
        let mut r = Reader::new(&bytes[6..]);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.int().unwrap()), (3, 14, 2));
    }
}
