mod support;

use std::collections::BTreeMap;

use protocol_sync::client::extract_client;
use protocol_sync::error::Error;
use protocol_sync::matching::{OverridesSection, build_protocol};
use support::*;

fn base_fixture() -> (&'static str, protocol_sync::protocol::Extract, protocol_sync::protocol::ProtocolFile) {
    let release = "100_fixture-js-base";
    let events = vec![
        Message::new("AlphaEvent", 10, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 20, "BetaEvent", count_event("BetaEvent", "BetaParser")),
        Message::new("EmptyOneEvent", 30, "EmptyOneEvent", empty_event("EmptyOneEvent", "EmptyOneParser")),
        Message::new("EmptyTwoEvent", 40, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "EmptyTwoParser")),
    ];
    let composers = vec![
        Message::new("OneComposer", 50, "OneComposer", value_composer("OneComposer")),
        Message::new("TwoComposer", 60, "TwoComposer", empty_composer("TwoComposer")),
        Message::new("ThreeComposer", 70, "ThreeComposer", empty_composer("ThreeComposer")),
        Message::new("HelloComposer", 100, "HelloComposer", hello_composer("HelloComposer", release, "getMessageArray")),
    ];
    let launcher = build_launcher(release, &events, &composers);
    let extract = extract_client(&launcher, release).expect("extract");
    let protocol = protocol_fixture(release, &events, &composers);
    (release, extract, protocol)
}

fn events_override(pairs: &[(&str, Option<u16>)]) -> OverridesSection {
    OverridesSection {
        incoming: pairs.iter().map(|(name, id)| ((*name).to_string(), *id)).collect::<BTreeMap<_, _>>(),
        outgoing: BTreeMap::new(),
    }
}

#[test]
fn maps_unchanged_changed_new_and_hello_messages() {
    let (_, base, base_protocol) = base_fixture();
    let next_release = "101_fixture-js-next";
    let next_events = vec![
        Message::new("AlphaEvent", 20, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 10, "BetaEvent", count_event_changed("BetaEvent", "BetaParser")),
        Message::new("NewEvent", 50, "NewEvent", triple_event("NewEvent", "NewParser")),
        Message::new("EmptyOneEvent", 40, "EmptyOneEvent", empty_event("EmptyOneEvent", "EmptyOneParser")),
        Message::new("EmptyTwoEvent", 30, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "EmptyTwoParser")),
    ];
    let next_composers = vec![
        Message::new("OneComposer", 60, "OneComposer", value_composer("OneComposer")),
        Message::new("TwoComposer", 70, "TwoComposer", empty_composer("TwoComposer")),
        Message::new("ThreeComposer", 50, "ThreeComposer", empty_composer("ThreeComposer")),
        Message::new("NewComposer", 80, "NewComposer", pair_composer("NewComposer")),
        Message::new("HelloComposer", 200, "HelloComposer", hello_composer("HelloComposer", next_release, "getMessageArray")),
    ];
    let launcher = build_launcher_with(next_release, &next_events, &next_composers, &["fixture_cap_three"]);
    let target = extract_client(&launcher, next_release).expect("target");
    assert_ne!(
        base.events.iter().find(|entry| entry.id == 20).expect("base BetaEvent").primary,
        target.events.iter().find(|entry| entry.class_var == "BetaEvent").expect("target BetaEvent").primary
    );
    let built = build_protocol(&base, &base_protocol, &target, None, 0.9).expect("protocol");
    assert_eq!(
        built.protocol.incoming,
        BTreeMap::from([
            ("Alpha".to_string(), 20),
            ("Beta".to_string(), 10),
            ("EmptyOne".to_string(), 40),
            ("EmptyTwo".to_string(), 30),
        ])
    );
    assert_eq!(
        built.protocol.outgoing,
        BTreeMap::from([
            ("Hello".to_string(), 200),
            ("One".to_string(), 60),
            ("Three".to_string(), 50),
            ("Two".to_string(), 70),
        ])
    );
    assert_eq!(built.report.hello.name, "Hello");
    assert_eq!(built.report.hello.id, 200);
    assert_eq!(built.protocol.release.build, next_release);
    assert_eq!(built.protocol.release.major, 101);
    assert_eq!(built.protocol.handshake.client_type, TYPE);
    assert_eq!(built.protocol.handshake.capabilities, vec!["fixture_cap_three".to_string()]);
    assert_eq!(built.report.events.counts.fuzzy, 1);
    assert_eq!(built.report.events.new_unmatched.len(), 1);
    assert_eq!(built.report.events.new_unmatched[0].id, 50);
    assert_eq!(built.report.events.new_unmatched[0].class_var, "NewEvent");
    assert_eq!(built.report.composers.new_unmatched.len(), 1);
    assert_eq!(built.report.composers.new_unmatched[0].id, 80);
    assert_eq!(built.report.composers.new_unmatched[0].class_var, "NewComposer");
}

#[test]
fn colliding_new_messages_stay_unresolved_until_overridden() {
    let base_release = "110_fixture-js-base";
    let next_release = "111_fixture-js-next";
    let base_events = vec![
        Message::new("EmptyOneEvent", 10, "EmptyOneEvent", empty_event("EmptyOneEvent", "OneParser")),
        Message::new("EmptyTwoEvent", 20, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "TwoParser")),
    ];
    let base_composers =
        vec![Message::new("HelloComposer", 100, "HelloComposer", hello_composer("HelloComposer", base_release, "getMessageArray"))];
    let base = extract_client(&build_launcher(base_release, &base_events, &base_composers), base_release).expect("base");
    let base_protocol = protocol_fixture(base_release, &base_events, &base_composers);
    let next_events = vec![
        Message::new("EmptyOneEvent", 30, "EmptyOneEvent", empty_event("EmptyOneEvent", "OneParser")),
        Message::new("EmptyNewEvent", 10, "EmptyNewEvent", empty_event("EmptyNewEvent", "NewParser")),
        Message::new("EmptyTwoEvent", 20, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "TwoParser")),
    ];
    let next_composers =
        vec![Message::new("HelloComposer", 200, "HelloComposer", hello_composer("HelloComposer", next_release, "getMessageArray"))];
    let target = extract_client(&build_launcher(next_release, &next_events, &next_composers), next_release).expect("target");
    let error = build_protocol(&base, &base_protocol, &target, None, 0.9).expect_err("mismatch");
    let Error::Mismatch(mismatch) = error else {
        panic!("expected mismatch, got {error}");
    };
    assert!(mismatch.report.events.unresolved.contains(&"EmptyOne".to_string()));
    assert!(mismatch.report.events.unresolved.contains(&"EmptyTwo".to_string()));
    let overrides = OverridesSection {
        incoming: BTreeMap::from([
            ("EmptyNew".to_string(), Some(10)),
            ("EmptyOne".to_string(), Some(30)),
            ("EmptyTwo".to_string(), Some(20)),
        ]),
        outgoing: BTreeMap::new(),
    };
    let built = build_protocol(&base, &base_protocol, &target, Some(&overrides), 0.9).expect("protocol");
    assert_eq!(
        built.protocol.incoming,
        BTreeMap::from([("EmptyNew".to_string(), 10), ("EmptyOne".to_string(), 30), ("EmptyTwo".to_string(), 20),])
    );
    assert_eq!(built.protocol.outgoing, BTreeMap::from([("Hello".to_string(), 200)]));
}

#[test]
fn an_override_can_drop_a_removed_message() {
    let base_release = "120_fixture-js-base";
    let next_release = "121_fixture-js-next";
    let base_events = vec![
        Message::new("AlphaEvent", 10, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 20, "BetaEvent", count_event("BetaEvent", "BetaParser")),
    ];
    let base_composers =
        vec![Message::new("HelloComposer", 100, "HelloComposer", hello_composer("HelloComposer", base_release, "getMessageArray"))];
    let base = extract_client(&build_launcher(base_release, &base_events, &base_composers), base_release).expect("base");
    let base_protocol = protocol_fixture(base_release, &base_events, &base_composers);
    let target = extract_client(
        &build_launcher(
            next_release,
            &[Message::new("AlphaEvent", 20, "AlphaEvent", text_event("AlphaEvent", "AlphaParser"))],
            &[Message::new("HelloComposer", 200, "HelloComposer", hello_composer("HelloComposer", next_release, "getMessageArray"))],
        ),
        next_release,
    )
    .expect("target");
    assert!(build_protocol(&base, &base_protocol, &target, None, 0.9).is_err());
    let overrides = events_override(&[("BetaEvent", None)]);
    let built = build_protocol(&base, &base_protocol, &target, Some(&overrides), 0.9).expect("protocol");
    assert_eq!(built.protocol.incoming, BTreeMap::from([("Alpha".to_string(), 20)]));
    assert_eq!(built.report.events.dropped, vec!["Beta".to_string()]);
}
