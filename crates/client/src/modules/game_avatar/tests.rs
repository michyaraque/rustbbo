use proto::wire::{Reader, Writer};

use super::Units;

fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    out[6..].to_vec()
}

fn feed(units: &mut Units, name: &str, now_ms: f64, f: impl FnOnce(&mut Writer)) {
    let b = body(f);
    units.handle(name, &mut Reader::new(&b), now_ms, &mut Default::default()).unwrap();
}

#[test]
fn pet_units_follow_statuses_figures_and_gestures() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    let pet = units.map[&5].pet.as_ref().unwrap();
    assert!(pet.object.riding);
    assert_eq!((pet.object.figure.palette_id, pet.object.direction), (Some(2), 90));
    feed(&mut units, "UserUpdate", 100.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(4).int(2).int(0).str("/sit 0.0/gst sml/").int(0);
    });
    let pet = &units.map[&5].pet.as_ref().unwrap().object;
    assert_eq!((pet.posture.as_str(), pet.gesture.as_str(), pet.head_direction, pet.direction), ("sit", "sml", Some(180), 90));
    feed(&mut units, "PetFigureUpdate", 200.0, |w| {
        w.int(5).int(77).int(0).int(6).str("ff00ff").int(0).int(1).int(2).int(3).int(4).bool(true).bool(false);
    });
    feed(&mut units, "UserUpdate", 300.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(2).int(2).int(0).str("/gst joy/").int(0);
    });
    let pet = &units.map[&5].pet.as_ref().unwrap().object;
    assert_eq!((pet.figure.palette_id, pet.figure.color, pet.riding), (Some(6), Some(0xFF00FF), false));
    assert_eq!(pet.figure.custom_parts.len(), 1);
    assert_eq!((pet.posture.as_str(), pet.gesture.as_str()), ("sit", "joy"), "a lone gesture keeps the posture");
}

#[test]
fn a_user_blocked_before_joining_shows_nothing_until_unblocked() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    units.map.get_mut(&5).unwrap().info.kind = proto::messages::UnitKind::User;
    let mut social = crate::session::social::Social::default();
    social.blocked.insert(77);
    units.mark_blocked(&social);
    assert!(units.map[&5].blocked && units.map[&5].info.name.is_empty() && units.map[&5].info.figure.is_empty());
    units.unblock(77);
    assert_eq!((units.map[&5].blocked, units.map[&5].info.name.as_str()), (false, "Rex"));
}
