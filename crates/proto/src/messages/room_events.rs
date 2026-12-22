use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoomEventData {
    pub ad_id: i32,
    pub owner_avatar_id: i32,
    pub owner_avatar_name: String,
    pub flat_id: i32,
    pub event_type: i32,
    pub event_name: String,
    pub event_description: String,
    pub minutes_since_creation: i32,
    pub minutes_until_expiration: i32,
    pub category_id: i32,
}

impl RoomEventData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            ad_id: r.int()?,
            owner_avatar_id: r.int()?,
            owner_avatar_name: r.string()?,
            flat_id: r.int()?,
            event_type: r.int()?,
            event_name: r.string()?,
            event_description: r.string()?,
            minutes_since_creation: r.int()?,
            minutes_until_expiration: r.int()?,
            category_id: r.int()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditRoomEvent {
    pub ad_id: i32,
    pub name: String,
    pub description: String,
}

impl Outgoing for EditRoomEvent {
    const NAME: &'static str = "EditEvent";

    fn write(&self, w: &mut Writer) {
        w.int(self.ad_id).str(&self.name).str(&self.description);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAdError {
    pub code: i32,
    pub filtered_text: String,
}

impl RoomAdError {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { code: r.int()?, filtered_text: r.string()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_event_fields_in_wire_order() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(8).int(3).str("Ana").int(40).int(1).str("Party").str("Bring hats").int(15).int(105).int(2);
        w.finish();
        let data = RoomEventData::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!((data.ad_id, data.owner_avatar_id, data.owner_avatar_name.as_str(), data.flat_id), (8, 3, "Ana", 40));
        assert_eq!((data.event_type, data.event_name.as_str(), data.event_description.as_str()), (1, "Party", "Bring hats"));
        assert_eq!((data.minutes_since_creation, data.minutes_until_expiration, data.category_id), (15, 105, 2));
    }
}
