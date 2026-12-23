use plugins::actions::{Action, Argument, Place};
use plugins::api::Call;
use plugins::guest::native::with_client;
use plugins::message::{Input, Output};
use plugins::prelude::*;
use plugins::program::{Part, Runtime};
use plugins::settings::Saved;
use plugins::ui::{Change, Kind, Touch};
use plugins::{events::EventKind, wire};

#[plugin]
struct Example {
    still: bool,
    #[default(80)]
    light: u8,
    #[default("ping")]
    word: String,
    #[skip]
    heard: u32,
    #[skip]
    #[default(3)]
    most: u32,
}

#[events]
impl Events for Example {
    fn walk(&mut self, step: &mut Walk) {
        if self.still {
            step.cancel();
        }
        step.tile.x += 1;
    }

    fn chat(&mut self, line: &mut Line) {
        if line.contains(&self.word) {
            self.heard += 1;
            Sound::CuckooClock.play();
        }
    }
}

#[actions]
impl Example {
    /// Stops walking.
    #[key(Key::F6)]
    #[command("still")]
    fn stand_still(&mut self) {
        self.still = !self.still;
    }

    #[menu(Menu::User, "Copy the look")]
    #[command("clone")]
    fn copy_look(&mut self, user: User) {
        Me.wear(&user.look);
    }

    #[window("Example", width = 320)]
    #[command("example")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Stand still", &mut self.still);
        ui.slider("Light", &mut self.light, 0..=255);
    }
}

#[plugin]
struct Quiet;

fn pip() -> User {
    User { index: 3, id: 7, name: "Pip".into(), look: Look::new("hd-180-1", Gender::Male), ..User::default() }
}

fn client(call: Call) -> Vec<u8> {
    match call {
        Call::Users(_) => wire::encode(&Some(pip())),
        _ => wire::encode(&()),
    }
}

#[test]
fn a_field_begins_with_its_first_value() {
    let Example { still, light, word, heard, most } = Example::default();
    assert_eq!((still, light, word.as_str(), heard, most), (false, 80, "ping", 0, 3));
}

#[test]
fn a_plugin_only_hears_the_events_it_writes() {
    let mut plugin = Runtime::<Example>::default();
    let Output::Description(description) = plugin.answer(Input::Describe) else { panic!("no description") };
    assert_eq!(description.heard, [EventKind::Walk, EventKind::Chat]);
    let Output::Heard(event) = plugin.answer(Input::Hear(Walk::new((4, 5)).into())) else { panic!("no answer") };
    assert_eq!((event.is_cancelled(), event), (false, Walk::new((5, 5)).into()));
    plugin.answer(Input::act(0, Argument::Nothing));
    let Output::Heard(event) = plugin.answer(Input::Hear(Walk::new((4, 5)).into())) else { panic!("no answer") };
    assert!(event.is_cancelled());
}

#[test]
fn a_method_appears_where_it_says() {
    let actions = Example::default().actions();
    assert_eq!((actions.len(), actions[0].help.as_ref()), (3, "Stops walking."));
    assert!(matches!(&actions[1].places[..], [Place::Command(_), Place::Menu { at: Menu::User, .. }]));
    assert!(actions[2].places.iter().any(|place| matches!(place, Place::Window { width: 320, .. })));
}

#[test]
fn a_command_finds_the_user_by_name() {
    with_client(client, || {
        let mut plugin = Runtime::<Example>::default();
        assert_eq!(plugin.answer(Input::act(1, Argument::Words("pip".into()))), Output::Done);
        assert_eq!(plugin.answer(Input::act(1, Argument::User(pip()))), Output::Done);
        assert_eq!(plugin.answer(Input::act(1, Argument::Nothing)), Output::Done);
    });
}

#[test]
fn settings_come_back_and_what_is_not_understood_keeps_its_first_value() {
    let mut plugin = Runtime::<Example>::default();
    plugin.answer(Input::Start { settings: Some(r#"{"still":true,"light":"much","gone":1}"#.into()) });
    let Output::Saved(saved) = plugin.answer(Input::Save) else { panic!("nothing saved") };
    assert_eq!(Saved::read(&saved), Saved::read(r#"{"still":true,"light":80,"word":"ping"}"#));
}

#[test]
fn touching_a_window_changes_the_plugin() {
    let mut plugin = Runtime::<Example>::default();
    let touch = Some(Touch { id: 0, change: Change::Clicked });
    let Output::View(widgets) = plugin.answer(Input::View { action: 2, given: Argument::Nothing, touch }) else { panic!("no view") };
    assert!(matches!(widgets[0].kind, Kind::Toggle { is_on: true, .. }));
}

#[test]
fn a_plugin_needs_neither_events_nor_actions() {
    let quiet = Quiet;
    assert!(quiet.heard().is_empty() && quiet.actions().is_empty());
}

#[part]
struct Doors {
    #[default(true)]
    closed: bool,
}

#[events]
impl Events for Doors {
    fn walk(&mut self, step: &mut Walk) {
        if self.closed {
            step.cancel();
        }
    }

    fn started(&mut self) {
        self.closed = false;
    }
}

#[actions]
impl Doors {
    #[command("doors")]
    fn open(&mut self) {
        self.closed = false;
    }

    #[window("Doors")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Closed", &mut self.closed);
    }
}

#[saved]
struct Neighbour {
    name: String,
    look: Look,
}

#[plugin]
struct House {
    name: String,
    neighbours: Vec<Neighbour>,
    #[part]
    front: Doors,
    #[part]
    garden: Garden,
}

#[part]
struct Garden {
    #[default(3)]
    trees: u32,
}

#[events]
impl Events for House {
    fn walk(&mut self, step: &mut Walk) {
        step.tile.x += 1;
    }
}

#[actions]
impl House {
    #[command("house")]
    fn paint(&mut self, name: String) {
        self.name = name;
    }
}

#[test]
fn the_parts_of_a_plugin_hear_and_act_as_one() {
    let mut house = Runtime::<House>::default();
    let Output::Description(description) = house.answer(Input::Describe) else { panic!("no description") };
    assert_eq!(description.heard, [EventKind::Walk, EventKind::Started]);
    let names: Vec<String> = description.actions.iter().map(Action::path).collect();
    assert_eq!(names, ["House::paint", "Doors::open", "Doors::panel"]);

    let walk = |house: &mut Runtime<House>| {
        let Output::Heard(event) = house.answer(Input::Hear(Walk::new((4, 5)).into())) else { panic!("no answer") };
        (event.is_cancelled(), event)
    };
    assert!(walk(&mut house).0);
    house.answer(Input::act(1, Argument::Nothing));
    assert_eq!(walk(&mut house), (false, Walk::new((5, 5)).into()));
    let touch = Some(Touch { id: 0, change: Change::Clicked });
    house.answer(Input::View { action: 2, given: Argument::Nothing, touch });
    assert!(walk(&mut house).0);
}

#[test]
fn settings_travel_as_a_text_and_can_be_forgotten() {
    let mut house = House { name: "Mill".into(), ..House::default() };
    house.neighbours.push(Neighbour { name: "Pip".into(), look: pip().look });
    (house.front.closed, house.garden.trees) = (false, 9);
    let text = house.settings();
    assert_eq!(
        Saved::read(&text),
        Saved::read(
            r#"{"front":{"closed":false},"garden":{"trees":9},"name":"Mill","neighbours":[{"name":"Pip","look":{"figure":"hd-180-1","gender":"Male"}}]}"#
        )
    );
    house.forget_settings();
    assert_eq!((house.name.as_str(), house.front.closed, house.garden.trees), ("", true, 3));
    assert!(!house.use_settings("hello") && !house.use_settings(r#"{"other":1}"#));
    assert!(house.use_settings(&text));
    assert_eq!(house.settings(), text);
}
