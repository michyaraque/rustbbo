mod support;

use protocol_sync::client::extract_client;
use support::*;

const RELEASE: &str = "100_fixture-js-base";

fn events() -> Vec<Message> {
    vec![
        Message::new("AlphaEvent", 10, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 20, "BetaEvent", count_event("BetaEvent", "BetaParser")),
        Message::new("EmptyOneEvent", 30, "EmptyOneEvent", empty_event("EmptyOneEvent", "EmptyOneParser")),
        Message::new("EmptyTwoEvent", 40, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "EmptyTwoParser")),
    ]
}

fn composers(method: &str) -> Vec<Message> {
    vec![
        Message::new("OneComposer", 50, "OneComposer", value_composer("OneComposer")),
        Message::new("TwoComposer", 60, "TwoComposer", empty_composer("TwoComposer")),
        Message::new("ThreeComposer", 70, "ThreeComposer", empty_composer("ThreeComposer")),
        Message::new("HelloComposer", 100, "HelloComposer", hello_composer("HelloComposer", RELEASE, method)),
    ]
}

#[test]
fn extracts_messages_hello_key_and_subprotocol() {
    let events = events();
    let mut composers = composers("getMessageArray");
    if let Some(hello) = composers.iter_mut().find(|entry| entry.name == "HelloComposer") {
        hello.literal = Some("1e2");
    }
    let launcher = build_launcher(RELEASE, &events, &composers);
    let result = extract_client(&launcher, RELEASE).expect("extract");
    assert_eq!(result.events.iter().map(|entry| entry.id).collect::<Vec<_>>(), vec![10, 20, 30, 40]);
    assert_eq!(result.composers.iter().map(|entry| entry.id).collect::<Vec<_>>(), vec![50, 60, 70, 100]);
    assert_eq!(result.hello_composer_id, 100);
    assert_eq!(result.hello.release, RELEASE);
    assert_eq!(result.hello.kind, TYPE);
    assert_eq!(result.hello.capabilities, vec!["fixture_cap_one".to_string(), "fixture_cap_two".to_string()]);
    assert_eq!(result.key, support::key());
    assert_eq!(result.subprotocol, SUBPROTOCOL);
    assert!(result.events.iter().all(|entry| !entry.primary.is_empty() && !entry.detail.is_empty() && !entry.tokens.is_empty()));
}

#[test]
fn accepts_an_obfuscated_hello_method() {
    let events = events();
    let composers = composers("_rHello");
    let launcher = build_launcher(RELEASE, &events, &composers);
    let result = extract_client(&launcher, RELEASE).expect("extract");
    assert_eq!(result.hello_composer_id, 100);
    assert_eq!(result.hello.release, RELEASE);
}

#[test]
fn message_structure_ignores_generated_class_names() {
    let events = events();
    let composers = composers("getMessageArray");
    let launcher = build_launcher(RELEASE, &events, &composers);
    let result = extract_client(&launcher, RELEASE).expect("extract");
    let one = result.events.iter().find(|entry| entry.id == 30).expect("one");
    let two = result.events.iter().find(|entry| entry.id == 40).expect("two");
    assert_eq!(one.primary, two.primary);
    assert_eq!(one.detail, two.detail);
    assert_eq!(one.tokens, two.tokens);
}

#[test]
fn refuses_a_client_for_another_release() {
    let events = events();
    let composers = composers("getMessageArray");
    let launcher = build_launcher(RELEASE, &events, &composers);
    let error = extract_client(&launcher, "101_fixture-js-other").expect_err("wrong release");
    assert!(error.to_string().contains("hello message not found"));
}
