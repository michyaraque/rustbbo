use proto::messages::{AdRoom, EventCategory, PurchaseRoomAd, RoomAdPurchaseInfo};

use super::room::Sink;

const DURATION_MINUTES: i32 = 120;

pub fn categories() -> Vec<EventCategory> {
    (1..=4).map(|id| EventCategory { id, name: format!("category_{id}"), visible: true }).collect()
}

pub fn purchase_info() -> RoomAdPurchaseInfo {
    let room = |id: i32, name: &str| AdRoom { id, name: name.into(), has_controllers: false };
    RoomAdPurchaseInfo { vip: false, rooms: vec![room(1, "Demo room"), room(2, "A second demo room with a long name")] }
}

pub fn publish(out: &mut impl Sink, ad: &PurchaseRoomAd) -> Result<(), String> {
    out.send("RoomEvent", |w| {
        w.int(1).int(1).str("Demo").int(ad.flat_id).int(1).str(&ad.name).str(&ad.description).int(0).int(DURATION_MINUTES).int(ad.category_id);
    })
}
