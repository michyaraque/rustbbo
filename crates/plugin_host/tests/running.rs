use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Instant;

use plugin_host::{Engine, Fault, Machine};
use plugins::actions::Argument;
use plugins::api::Call;
use plugins::events::{Line, Walk};
use plugins::message::{Input, Output};
use plugins::objects::{Gender, Look, User};
use plugins::permission::Permission;
use plugins::wire;

fn program() -> &'static [u8] {
    static PROGRAM: OnceLock<Vec<u8>> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/example");
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("example");
        let built = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--release", "--target", "wasm32-unknown-unknown", "--target-dir"])
            .arg(&target)
            .current_dir(folder)
            .status()
            .expect("cargo builds the example");
        assert!(built.success(), "install the target with `rustup target add wasm32-unknown-unknown`");
        std::fs::read(target.join("wasm32-unknown-unknown/release/example.wasm")).expect("the example")
    })
}

fn open() -> Machine {
    Machine::open(&Engine::default(), program()).expect("the example works")
}

fn nobody(call: Call) -> Vec<u8> {
    panic!("asked for {call:?}")
}

fn act(name: &str, given: Argument) -> Input {
    let action = open().description().actions.iter().position(|action| action.name == name).expect("an action");
    Input::act(action as u32, given)
}

fn line(text: &str) -> Input {
    Input::Hear(Line::said("Pip", text).into())
}

#[test]
fn it_says_what_it_does_and_what_it_needs() {
    let machine = open();
    assert_eq!((machine.description().heard.len(), machine.description().actions.len()), (2, 5));
    let mut permissions = machine.permissions().to_vec();
    permissions.sort_by_key(|permission| permission.name());
    assert_eq!(permissions, [Permission::Chat, Permission::Look, Permission::Users]);
}

#[test]
fn it_answers_an_event_and_asks_the_client_meanwhile() {
    let mut machine = open();
    machine.ask(&Input::Start { settings: Some(r#"{"word":"pip"}"#.into()) }, &mut nobody).expect("started");
    let mut asked = Vec::new();
    let mut client = |call| {
        asked.push(call);
        wire::encode(&())
    };
    machine.ask(&line("Hola Pip"), &mut client).expect("heard");
    machine.ask(&line("Hola"), &mut client).expect("heard");
    assert_eq!(asked.len(), 1);
}

#[test]
fn an_action_changes_what_happens_later() {
    let mut machine = open();
    machine.ask(&act("toggle_still", Argument::Nothing), &mut nobody).expect("done");
    let Ok(Output::Heard(event)) = machine.ask(&Input::Hear(Walk::new((3, 4)).into()), &mut nobody) else { panic!("no answer") };
    assert!(event.is_cancelled());
    let user = User { index: 1, id: 2, name: "Pip".into(), look: Look::new("hd-180-1", Gender::Male), ..User::default() };
    let mut calls = 0;
    machine
        .ask(&act("copy_look", Argument::User(user)), &mut |_| {
            calls += 1;
            wire::encode(&())
        })
        .expect("done");
    assert_eq!(calls, 1);
}

#[test]
fn it_explains_why_it_breaks_and_is_stopped_when_it_never_ends() {
    let Err(Fault::Broken(why)) = open().ask(&act("stop_working", Argument::Nothing), &mut nobody) else { panic!("it goes on") };
    assert!(why.contains("on purpose") && why.contains("src/lib.rs") || why.contains("src\\lib.rs"), "{why}");
    assert_eq!(open().ask(&act("never_end", Argument::Nothing), &mut nobody), Err(Fault::TooSlow("`never_end`".into())));
}

#[test]
fn what_is_not_a_plugin_is_refused() {
    assert!(matches!(Machine::open(&Engine::default(), b"nothing"), Err(Fault::NotAPlugin(_))));
    assert!(matches!(Machine::open(&Engine::default(), b"\0asm\x01\0\0\0"), Err(Fault::NotAPlugin(_))));
}

#[test]
#[ignore = "it measures"]
fn how_long_it_takes() {
    const TIMES: u32 = 100_000;
    let start = Instant::now();
    let mut machine = open();
    println!("{} bytes, opened in {:?}", program().len(), start.elapsed());
    machine.ask(&Input::Start { settings: Some(r#"{"word":"pip"}"#.into()) }, &mut nobody).expect("started");
    for (name, input) in
        [("walk", Input::Hear(Walk::new((3, 4)).into())), ("chat", line("hola que tal")), ("chat with a call", line("hola pip"))]
    {
        let start = Instant::now();
        for _ in 0..TIMES {
            machine.ask(&input, &mut |_| wire::encode(&())).expect("heard");
        }
        println!("{name}: {:?}", start.elapsed() / TIMES);
    }
    let view = Input::View { action: 4, given: Argument::Nothing, touch: None };
    let start = Instant::now();
    for _ in 0..TIMES {
        machine.ask(&view, &mut nobody).expect("drawn");
    }
    println!("view: {:?}", start.elapsed() / TIMES);
    let start = Instant::now();
    let _ = machine.ask(&act("never_end", Argument::Nothing), &mut nobody);
    println!("stopped after {:?}", start.elapsed());
}
