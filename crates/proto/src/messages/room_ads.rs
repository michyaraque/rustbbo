use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdRoom {
    pub id: i32,
    pub name: String,
    pub has_controllers: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoomAdPurchaseInfo {
    pub vip: bool,
    pub rooms: Vec<AdRoom>,
}

impl RoomAdPurchaseInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let vip = r.bool()?;
        let rooms = (0..r.int()?.max(0))
            .map(|_| Ok(AdRoom { id: r.int()?, name: r.string()?, has_controllers: r.bool()? }))
            .collect::<WireResult<_>>()?;
        Ok(Self { vip, rooms })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.vip).int(self.rooms.len() as i32);
        for room in &self.rooms {
            w.int(room.id).str(&room.name).bool(room.has_controllers);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventCategory {
    pub id: i32,
    pub name: String,
    pub visible: bool,
}

pub fn parse_event_categories(r: &mut Reader) -> WireResult<Vec<EventCategory>> {
    (0..r.int()?.max(0)).map(|_| Ok(EventCategory { id: r.int()?, name: r.string()?, visible: r.bool()? })).collect()
}

pub fn write_event_categories(w: &mut Writer, categories: &[EventCategory]) {
    w.int(categories.len() as i32);
    for category in categories {
        w.int(category.id).str(&category.name).bool(category.visible);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseRoomAd {
    pub page_id: i32,
    pub offer_id: i32,
    pub flat_id: i32,
    pub name: String,
    pub extended: bool,
    pub description: String,
    pub category_id: i32,
}

impl PurchaseRoomAd {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            page_id: r.int()?,
            offer_id: r.int()?,
            flat_id: r.int()?,
            name: r.string()?,
            extended: r.bool()?,
            description: r.string()?,
            category_id: r.int()?,
        })
    }
}

impl Outgoing for PurchaseRoomAd {
    const NAME: &'static str = "PurchaseRoomAd";

    fn write(&self, w: &mut Writer) {
        w.int(self.page_id).int(self.offer_id).int(self.flat_id).str(&self.name).bool(self.extended).str(&self.description).int(self.category_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn purchase_info_and_categories_round_trip() {
        let info = RoomAdPurchaseInfo { vip: true, rooms: vec![AdRoom { id: 7, name: "Garden".into(), has_controllers: false }] };
        assert_eq!(RoomAdPurchaseInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap(), info);
        let categories = vec![EventCategory { id: 3, name: "Games".into(), visible: true }];
        assert_eq!(parse_event_categories(&mut Reader::new(&body(|w| write_event_categories(w, &categories)))).unwrap(), categories);
    }

    #[test]
    fn a_purchase_is_written_in_the_reference_order() {
        let ad = PurchaseRoomAd { page_id: 1, offer_id: 2, flat_id: 3, name: "Party".into(), extended: true, description: "Hats".into(), category_id: 4 };
        let expected = body(|w| {
            w.int(1).int(2).int(3).str("Party").bool(true).str("Hats").int(4);
        });
        let written = body(|w| ad.write(w));
        assert_eq!(written, expected);
        assert_eq!(PurchaseRoomAd::parse(&mut Reader::new(&written)).unwrap(), ad);
    }
}
