use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use plugin_host::{Engine, Machine};
use plugins::actions::Argument;
use plugins::api::Call;
use plugins::events::{Answer, Event, EventKind, PacketIn, PacketOut, ShopPages, WebPage};
use plugins::market::ShopPage;
use plugins::message::{Input, Output};
use plugins::packets::{Incoming, Outgoing, PacketName};
use plugins::permission::Permission;
use plugins::wire;

fn program() -> &'static [u8] {
    static PROGRAM: OnceLock<Vec<u8>> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("low_level");
        let built = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--release", "--target", "wasm32-unknown-unknown", "--target-dir"])
            .arg(&target)
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/low_level"))
            .status()
            .expect("cargo builds the plugin");
        assert!(built.success(), "install the target with `rustup target add wasm32-unknown-unknown`");
        std::fs::read(target.join("wasm32-unknown-unknown/release/low_level.wasm")).expect("the plugin")
    })
}

fn open() -> Machine {
    Machine::open(&Engine::default(), program()).expect("it works")
}

/// Runs an action and gives the calls it makes. Whatever it asks for is answered with a yes, and the time does not pass.
fn act(machine: &mut Machine, name: &str) -> Vec<Call> {
    let action = machine.description().actions.iter().position(|action| action.name == name).expect("an action");
    let mut calls = Vec::new();
    let input = Input::act(action as u32, Argument::Nothing);
    machine.ask(&input, &mut |call| record(&mut calls, call)).expect("it is done");
    calls
}

fn record(calls: &mut Vec<Call>, call: Call) -> Vec<u8> {
    let now = matches!(&call, Call::Clock(_)).then(|| wire::encode(&Duration::ZERO)).filter(|_| call.is_read());
    calls.push(call);
    now.unwrap_or_else(|| wire::encode(&true))
}

fn text_of(calls: &[Call]) -> String {
    format!("{calls:?}")
}

#[test]
fn it_says_which_messages_it_wants_and_needs_permission_for_them() {
    let machine = open();
    let wanted = [PacketName::In(Incoming::Chat), PacketName::In(Incoming::Shout), PacketName::Out(Outgoing::Dance)];
    assert_eq!(machine.description().packets, wanted);
    assert!(machine.description().heard.contains(&EventKind::Payment));
    for permission in [Permission::Packets, Permission::Purse, Permission::Navigator, Permission::Web, Permission::ReadClipboard] {
        assert!(machine.permissions().contains(&permission), "{permission:?}");
    }
    assert!(!machine.permissions().contains(&Permission::Trade));
}

#[test]
fn it_changes_the_first_fields_of_a_message_and_stops_another() {
    let mut machine = open();
    let mut arrived = PacketIn::new(Incoming::Chat, Vec::new());
    arrived.write((3, "hola", 9));
    let mut nobody = |call| panic!("asked for {call:?}");
    let Ok(Output::Heard(Event::PacketIn(heard))) = machine.ask(&Input::Hear(arrived.into()), &mut nobody) else { panic!("no answer") };
    assert_eq!(heard.read(), Some((3, "HOLA".to_owned(), 9)));
    let dance = PacketOut::new(Outgoing::Dance, vec![0, 0, 0, 1]);
    let Ok(Output::Heard(event)) = machine.ask(&Input::Hear(dance.into()), &mut nobody) else { panic!("no answer") };
    assert!(event.is_cancelled());
}

#[test]
fn what_it_asks_for_arrives_as_an_event() {
    let mut machine = open();
    let asked = text_of(&act(&mut machine, "look_around"));
    assert!(asked.contains("AskPages") && asked.contains("AskList") && asked.contains("MarketSearch"), "{asked}");
    let page = ShopPage { id: 4, name: "Chairs".into(), parent: None, offers: 2 };
    machine.ask(&Input::Hear(ShopPages { pages: vec![page] }.into()), &mut |_| Vec::new()).expect("heard");
    let asked = act(&mut machine, "buy");
    assert!(text_of(&asked).contains("AskOffers { page: 4 }"), "{asked:?}");
    let refused = WebPage { address: "https://example.com/".into(), answer: Answer::Refused(404) };
    machine.ask(&Input::Hear(refused.into()), &mut |_| Vec::new()).expect("heard");
}

#[test]
fn a_timer_goes_on_until_it_is_stopped() {
    let mut machine = open();
    act(&mut machine, "tick");
    let mut calls = Vec::new();
    for _ in 0..5 {
        machine.ask(&Input::Wake { number: 1 }, &mut |call| record(&mut calls, call)).expect("heard");
    }
    assert_eq!(text_of(&calls).matches("Forget { number: 1 }").count(), 1, "{calls:?}");
    let saved = act(&mut machine, "save_pages");
    let Some(Call::Storage(saved)) = saved.first() else { panic!("{saved:?}") };
    assert!(format!("{saved:?}").contains(&format!("{:?}", b"3".to_vec())), "{saved:?}");
}
