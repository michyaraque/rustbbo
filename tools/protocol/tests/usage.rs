mod support;

use std::collections::BTreeMap;

use protocol_sync::client::extract_client;
use protocol_sync::error::Error;
use protocol_sync::matching::{Built, build_protocol};
use protocol_sync::usage::{Evidence, Site, pair_by_usage};
use support::*;

const BASE: &str = "140_fixture-js-base";
const NEXT: &str = "141_fixture-js-next";
const TRADE: [&str; 4] = ["trading", "offer", "partner", "confirm"];
const QUESTS: [&str; 4] = ["quest", "campaign", "tracker", "progress"];
const WALLET: [&str; 4] = ["purse", "credits", "balance", "currency"];
const ROSTER: [&str; 4] = ["roster", "avatars", "outfit", "switcher"];

fn used(var: &str, words: [&str; 4]) -> String {
    let calls = |from: usize| -> String {
        (from..from + 12).map(|step| format!("this.{}{}.{}(),", words[step % 4], step, words[(step / 4 + 1) % 4])).collect()
    };
    format!("{}var Use{var}=class{{run(){{{}this.connection.send(new {var}),{}this.done()}}}};", empty_composer(var), calls(0), calls(12))
}

fn build(base: &[(&'static str, u16, String)], next: &[(&'static str, u16, String)]) -> Result<Built, Error> {
    let messages = |release: &str, entries: &[(&'static str, u16, String)]| {
        let mut composers: Vec<Message> = entries.iter().map(|(name, id, code)| Message::new(name, *id, name, code.clone())).collect();
        composers.push(Message::new("Hello", 900, "Hello", hello_composer("Hello", release, "getMessageArray")));
        composers
    };
    let events = [Message::new("Alpha", 10, "Alpha", text_event("Alpha", "AlphaParser"))];
    let (old, new) = (messages(BASE, base), messages(NEXT, next));
    let from = extract_client(&build_launcher(BASE, &events, &old), BASE)?;
    let to = extract_client(&build_launcher(NEXT, &events, &new), NEXT)?;
    build_protocol(&from, &protocol_fixture(BASE, &events, &old), &to, None, 0.9)
}

fn unresolved(result: Result<Built, Error>) -> Vec<String> {
    match result {
        Err(Error::Mismatch(mismatch)) => mismatch.report.composers.unresolved,
        Err(error) => panic!("expected a mismatch, got {error}"),
        Ok(built) => panic!("expected a mismatch, got {:?}", built.protocol.outgoing),
    }
}

#[test]
fn equal_messages_are_told_apart_by_where_they_are_created() {
    let base = [("Trade", 1, used("Trade", TRADE)), ("Quests", 2, used("Quests", QUESTS)), ("Wallet", 3, used("Wallet", WALLET))];
    let next = [
        ("Trade", 21, used("Trade", TRADE)),
        ("Roster", 22, used("Roster", ROSTER)),
        ("Quests", 23, used("Quests", QUESTS)),
        ("Wallet", 24, used("Wallet", WALLET)),
    ];
    let built = build(&base, &next).expect("protocol");
    let expected = [("Hello", 900), ("Quests", 23), ("Trade", 21), ("Wallet", 24)];
    assert_eq!(built.protocol.outgoing, BTreeMap::from(expected.map(|(name, id)| (name.to_string(), id))));
    assert_eq!((built.report.composers.counts.usage, built.report.composers.counts.order), (3, 0));
    assert_eq!(built.report.composers.new_unmatched.iter().map(|entry| entry.id).collect::<Vec<_>>(), [22]);
}

#[test]
fn a_message_nobody_creates_goes_between_its_neighbours() {
    let base = [("Trade", 1, used("Trade", TRADE)), ("Idle", 2, empty_composer("Idle")), ("Wallet", 3, used("Wallet", WALLET))];
    let next = [
        ("Trade", 21, used("Trade", TRADE)),
        ("Roster", 22, used("Roster", ROSTER)),
        ("Idle", 23, empty_composer("Idle")),
        ("Wallet", 24, used("Wallet", WALLET)),
    ];
    let built = build(&base, &next).expect("protocol");
    assert_eq!(built.protocol.outgoing.get("Idle"), Some(&23));
    assert_eq!((built.report.composers.counts.usage, built.report.composers.counts.order), (2, 1));
}

#[test]
fn it_stops_when_the_place_does_not_tell_them_apart() {
    let base = [("Trade", 1, used("Trade", TRADE)), ("Wallet", 2, used("Wallet", WALLET))];
    let twins = [("Trade", 21, used("Trade", TRADE)), ("Copy", 22, used("Copy", TRADE)), ("Wallet", 23, used("Wallet", WALLET))];
    assert_eq!(unresolved(build(&base, &twins)), ["Trade"]);
    let idle = [("One", 1, empty_composer("One")), ("Wallet", 2, used("Wallet", WALLET))];
    let two_idle = [("One", 21, empty_composer("One")), ("Two", 22, empty_composer("Two")), ("Wallet", 23, used("Wallet", WALLET))];
    assert_eq!(unresolved(build(&idle, &two_idle)), ["One"]);
}

#[test]
fn a_message_that_replaces_another_does_not_take_its_name() {
    let base = [("Trade", 1, used("Trade", TRADE)), ("Quests", 2, used("Quests", QUESTS))];
    let next = [("Trade", 21, used("Trade", TRADE)), ("Roster", 22, used("Roster", ROSTER))];
    assert_eq!(unresolved(build(&base, &next)), ["Quests"]);
}

#[test]
fn places_in_another_order_are_not_trusted() {
    let site = |words: &str| vec![words.split(' ').map(str::to_owned).collect::<Site>()];
    let (trade, quests) = (site("accept the offer of the trade"), site("open every quest on this list"));
    let (left, right) = ([trade.as_slice(), quests.as_slice()], [quests.as_slice(), trade.as_slice()]);
    assert!(pair_by_usage(&left, &right).is_empty());
    assert_eq!(pair_by_usage(&left, &left), [(0, 0, Evidence::Usage), (1, 1, Evidence::Usage)]);
}
