use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use plugin_host::{Engine, Machine};
use plugins::actions::Argument;
use plugins::api::Call;
use plugins::events::{Click, Event, MoveFurni, Turn};
use plugins::message::{Input, Output};
use plugins::objects::Tile;
use plugins::permission::Permission;
use plugins::room::{Direction, Furni, FurniClass, FurniId, Held, Target};
use plugins::wire;

fn program() -> &'static [u8] {
    static PROGRAM: OnceLock<Vec<u8>> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("room");
        let built = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--release", "--target", "wasm32-unknown-unknown", "--target-dir"])
            .arg(&target)
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/room"))
            .status()
            .expect("cargo builds the plugin");
        assert!(built.success(), "install the target with `rustup target add wasm32-unknown-unknown`");
        std::fs::read(target.join("wasm32-unknown-unknown/release/room.wasm")).expect("the plugin")
    })
}

fn open() -> Machine {
    Machine::open(&Engine::default(), program()).expect("the plugin works")
}

fn lamp() -> Furni {
    let class = FurniClass {
        code: "lamp".into(),
        name: "Lamp".into(),
        on_wall: false,
        width: 1,
        length: 1,
        can_sit: false,
        can_lie: false,
        can_walk: false,
        colors: Vec::new(),
    };
    let (id, tile) = (FurniId { number: 7, on_wall: false }, Some(Tile { x: 2, y: 3 }));
    Furni { id, class, owner: "Pip".into(), owner_id: 1, tile, height: 0.0, direction: Direction::North, state: 0 }
}

fn hear(machine: &mut Machine, event: Event) -> (Event, usize) {
    let mut calls = 0;
    let answer = machine.ask(&Input::Hear(event), &mut |_| {
        calls += 1;
        wire::encode(&())
    });
    let Ok(Output::Heard(event)) = answer else { panic!("no answer: {answer:?}") };
    (event, calls)
}

fn act(machine: &mut Machine, name: &str, client: &mut dyn FnMut(Call) -> Vec<u8>) {
    act_on(machine, name, Argument::Nothing, client);
}

fn act_on(machine: &mut Machine, name: &str, given: Argument, client: &mut dyn FnMut(Call) -> Vec<u8>) {
    let action = machine.description().actions.iter().position(|action| action.name == name).expect("an action");
    machine.ask(&Input::act(action as u32, given), client).expect("done");
}

#[test]
fn only_what_it_uses_needs_a_permission() {
    let mut permissions = open().permissions().to_vec();
    permissions.sort_by_key(|permission| permission.name());
    assert_eq!(permissions, [Permission::Furni, Permission::Users]);
}

#[test]
fn a_click_is_turned_into_a_use() {
    let mut machine = open();
    let click = || Click::new(Target::Furni(lamp()), Some(Tile { x: 2, y: 3 }), Held::default()).into();
    let (heard, calls) = hear(&mut machine, click());
    assert_eq!((heard.is_cancelled(), calls), (false, 0));
    act(&mut machine, "toggle_one_click", &mut |_| Vec::new());
    let (heard, calls) = hear(&mut machine, click());
    assert_eq!((heard.is_cancelled(), calls), (true, 1));
}

#[test]
fn a_move_is_changed_and_a_turn_is_stopped() {
    let mut machine = open();
    let (heard, _) = hear(&mut machine, MoveFurni::new(lamp(), Tile { x: 5, y: 5 }, Direction::East).into());
    assert_eq!(heard, MoveFurni::new(lamp(), Tile { x: 5, y: 5 }, Direction::South).into());
    assert!(hear(&mut machine, Turn::new(Tile { x: 1, y: 1 }).into()).0.is_cancelled());
}

#[test]
fn a_rule_is_one_call_whatever_the_room_has() {
    let mut machine = open();
    let mut calls = Vec::new();
    act(&mut machine, "toggle_only_me", &mut |call| {
        calls.push(call);
        wire::encode(&())
    });
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|call| matches!(call, Call::Scenery(_))));
}

#[test]
fn a_furni_comes_from_its_menu_or_from_its_name() {
    for (given, asked) in [(Argument::Furni(lamp()), 1), (Argument::Words("Lamp".into()), 2)] {
        let mut calls = Vec::new();
        act_on(&mut open(), "hide", given, &mut |call| {
            let answer = if matches!(call, Call::Furniture(_)) { wire::encode(&vec![lamp()]) } else { wire::encode(&()) };
            calls.push(call);
            answer
        });
        assert_eq!(calls.len(), asked);
        assert!(matches!(calls.last(), Some(Call::Scenery(_))));
    }
}
