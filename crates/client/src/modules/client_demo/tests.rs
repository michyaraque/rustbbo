use assets::gamedata::Furnidata;
use proto::wire::Writer;

use super::catalog::DemoCatalog;
use super::room::{DemoRoom, Sink};

#[derive(Default)]
struct Recorder(Vec<String>);

impl Sink for Recorder {
    fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 0);
        body(&mut w);
        w.finish();
        let status = String::from_utf8_lossy(&bytes).contains("mv ");
        self.0.push(format!("{name}{}", if status { ":mv" } else { "" }));
        Ok(())
    }
}

#[test]
fn arrival_status_comes_one_tick_after_the_last_step() {
    let furnidata = Furnidata::parse(br#"{"roomitemtypes":{"furnitype":[]},"wallitemtypes":{"furnitype":[]}}"#).unwrap();
    let mut room = DemoRoom::new(&furnidata);
    room.walk_to(4, 5);
    let mut out = Recorder::default();
    room.tick(&mut out).unwrap();
    assert_eq!(out.0, vec!["UserUpdate:mv"]);
    room.tick(&mut out).unwrap();
    assert_eq!(out.0, vec!["UserUpdate:mv", "UserUpdate"]);
    room.tick(&mut out).unwrap();
    assert_eq!(out.0.len(), 2);
}

#[test]
fn purchase_charges_credits_and_fills_the_inventory() {
    let furnidata =
        Furnidata::parse(br#"{"roomitemtypes":{"furnitype":[{"id":30,"classname":"chair_norja"}]},"wallitemtypes":{"furnitype":[]}}"#)
            .unwrap();
    let mut room = DemoRoom::new(&furnidata);
    let mut catalog = DemoCatalog::new(&furnidata);
    let stock = room.stock.len();
    let mut out = Recorder::default();
    catalog.purchase(&mut out, &mut room, 10, 1000, 2).unwrap();
    assert_eq!(out.0, vec!["FurniListAddOrUpdate", "PurchaseOK", "CreditBalance"]);
    assert_eq!((catalog.credits, room.stock.len()), (1331, stock + 2));
    catalog.credits = 1;
    catalog.purchase(&mut out, &mut room, 10, 1000, 1).unwrap();
    assert_eq!(out.0.last().map(String::as_str), Some("NotEnoughBalance"));
}
