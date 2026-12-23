use std::path::Path;
use std::process::Command;

use plugin_host::{Engine, Machine};
use plugins::actions::{Argument, Offer};
use plugins::api::Call;
use plugins::events::Opening;
use plugins::message::{Input, Output};
use plugins::objects::User;
use plugins::overlay::{Anchor, Drawing};
use plugins::ui::{Change, Kind, PartValue, Touch, Widget};
use plugins::windows::Page;
use plugins::wire;

fn open() -> Machine {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/interface");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("interface");
    let built = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--release", "--target", "wasm32-unknown-unknown", "--target-dir"])
        .arg(&target)
        .current_dir(folder)
        .status()
        .expect("cargo builds the plugin");
    assert!(built.success(), "install the target with `rustup target add wasm32-unknown-unknown`");
    let program = std::fs::read(target.join("wasm32-unknown-unknown/release/interface.wasm")).expect("the plugin");
    let mut machine = Machine::open(&Engine::default(), &program).expect("the plugin works");
    machine.ask(&Input::Start { settings: Some(r#"{"clicks":7,"name":"Pip"}"#.into()) }, &mut nobody).expect("started");
    machine
}

fn nobody(call: Call) -> Vec<u8> {
    panic!("asked for {call:?}")
}

fn number(machine: &Machine, name: &str) -> u32 {
    machine.description().actions.iter().position(|action| action.name == name).expect("an action") as u32
}

fn draw(machine: &mut Machine, name: &str, touch: Option<(u32, Change)>) -> Vec<Widget> {
    let view =
        Input::View { action: number(machine, name), given: Argument::Nothing, touch: touch.map(|(id, change)| Touch { id, change }) };
    let Ok(Output::View(widgets)) = machine.ask(&view, &mut nobody) else { panic!("no view") };
    widgets
}

fn offer(machine: &mut Machine, name: &str, place: u32, given: Argument) -> Offer {
    let asked = Input::Offer { action: number(machine, name), place, given };
    let Ok(Output::Offer(offer)) = machine.ask(&asked, &mut nobody) else { panic!("no offer") };
    offer
}

#[test]
fn a_plugin_draws_its_interface_and_says_where_it_goes() {
    let mut machine = open();

    let tabs = draw(&mut machine, "widgets", Some((0, Change::Picked(3))));
    let Kind::Tabs { body, chosen: 3, .. } = &tabs[0].kind else { panic!("no tabs") };
    let Kind::View { file, parts } = &body[0].kind else { panic!("no view") };
    assert_eq!((file.as_ref(), parts[0].name.as_ref()), ("card.html", "who"));
    assert_eq!(parts[0].value, PartValue::Text("Pip".into()));
    let still = parts.iter().find(|part| part.name == "still").expect("the switch").id;

    let pip = || Argument::User(User { index: 2, name: "Pip".into(), ..User::default() });
    let place = machine.description().actions[number(&machine, "count") as usize].asked[0];
    assert_eq!(offer(&mut machine, "count", place, pip()), Offer::default());
    assert_eq!(offer(&mut machine, "count", place, Argument::User(User::default())), Offer { is_shown: false, ..Offer::default() });
    let place = machine.description().actions[number(&machine, "widgets") as usize].asked[0];
    assert_eq!(offer(&mut machine, "widgets", place, Argument::Nothing).count, 7);

    let event = |machine: &mut Machine| {
        let Ok(Output::Heard(event)) = machine.ask(&Input::Hear(Opening::new(Page::Catalog).into()), &mut nobody) else {
            panic!("no answer")
        };
        event.is_cancelled()
    };
    assert!(!event(&mut machine));
    draw(&mut machine, "widgets", Some((still, Change::Clicked)));
    assert!(event(&mut machine));

    let over = Input::Overlay { action: number(&machine, "marks") };
    let Ok(Output::Overlay(marks)) = machine.ask(&over, &mut |_| wire::encode(&None::<User>)) else { panic!("no overlay") };
    assert!(matches!((marks[0].at, &marks[0].drawing), (Anchor::Tile(_), Drawing::Tile { .. })));
}
