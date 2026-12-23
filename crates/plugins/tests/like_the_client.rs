//! The pretend client does what the real one does, so that a plugin that is wrong does not pass its tests.

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use plugins::prelude::*;
use plugins::testing::Client;

#[part]
struct Pedometer {
    steps: u32,
}

#[events]
impl Events for Pedometer {
    fn walk(&mut self) {
        self.steps += 1;
    }
}

#[part]
struct Dress {
    #[default("Pip")]
    of: String,
}

#[plugin]
struct Guide {
    is_loud: bool,
    is_still: bool,
    #[skip]
    pages: Vec<Page>,
    #[skip]
    last: Option<String>,
    #[skip]
    drawings: u32,
    notes: Vec<String>,
    #[part]
    pedometer: Pedometer,
    #[part]
    dress: Dress,
}

#[events]
impl Events for Guide {
    fn walk(&mut self, step: &mut Walk) {
        if self.is_still {
            step.cancel();
        }
    }

    fn page_opened(&mut self, opened: &Opened) {
        self.pages.push(opened.page);
    }
}

#[actions]
impl Guide {
    #[window("Guide")]
    #[command("guide")]
    fn panel(&mut self, ui: &mut Ui) {
        self.drawings += 1;
        if self.is_loud {
            Chat.shout("I am a guide");
        }
        if ui.button("Shout").clicked() {
            Chat.shout("Here");
        }
        if ui.button("Paste").clicked() {
            self.last = Clipboard.read();
        }
        for name in ["Pip", "Leo"] {
            let is_whole = ui.id(name, |ui| {
                ui.row(|ui| {
                    ui.avatar(&Look::new("hd-180-1", Gender::Male));
                    ui.column(|ui| {
                        ui.text(name).bold();
                        ui.text(format!("friend of {name}")).small();
                    });
                    if ui.button("Go").clicked() {
                        self.last = Some(format!("go {name}"));
                    }
                })
            });
            let _ = is_whole.tip("a person");
        }
    }

    #[key(Modifier::Ctrl, Key::B)]
    fn look_at_the_keys(&mut self) {
        self.last = Some(format!("{} {}", Modifier::Ctrl.is_held(), Modifier::Shift.is_held()));
    }

    #[command("home")]
    fn home(&mut self) {
        Me.walk((0, 0));
    }

    #[command("both")]
    fn both(&mut self) {
        Chat.run(":home");
        Page::Inventory.open();
        Page::Inventory.open();
    }

    #[command("save")]
    fn save(&mut self, name: String) {
        self.last = Some(Storage.save(&name, &self.notes).to_string());
    }

    #[panel(Panel::User, "Card", if !user.is_me)]
    fn card(&mut self, ui: &mut Ui, user: User) {
        ui.text(format!("card of {}", user.name));
    }

    #[overlay]
    fn marks(&mut self, over: &mut Overlay) {
        if let Some(user) = Users.selected() {
            over.user(&user).text("Chosen");
            over.tile((4, 7)).paint(Color::RED);
        }
    }
}

fn client() -> Client<Guide> {
    Client::with(Guide::default())
}

thread_local! {
    static BROKEN_AT: Cell<u32> = const { Cell::new(0) };
}

/// What a test says when it fails, and on which line of this file.
fn complaint(test: impl FnOnce()) -> (String, u32) {
    static LISTENS: Once = Once::new();
    LISTENS.call_once(|| {
        let usual = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            let at = panic.location().filter(|at| at.file().ends_with("like_the_client.rs"));
            BROKEN_AT.set(at.map_or(0, |at| at.line()));
            usual(panic);
        }));
    });
    let broken = panic::catch_unwind(AssertUnwindSafe(test)).expect_err("it had to fail");
    let text = broken.downcast_ref::<String>().cloned().or_else(|| broken.downcast_ref::<&str>().map(|text| (*text).to_owned()));
    (text.expect("a text"), BROKEN_AT.get())
}

/// The line of this file where this is written first.
fn line_of(text: &str) -> u32 {
    let line = include_str!("like_the_client.rs").lines().position(|line| line.contains(text)).expect("it is written");
    line as u32 + 1
}

#[test]
fn the_failures_are_on_the_line_of_the_author() {
    let (why, line) = complaint(|| client().command("nothing"));
    assert!(why.starts_with("the plugin has no command nothing") && line == line!() - 1, "{line} {why}");

    let mut loud = Client::with(Guide { is_loud: true, ..Guide::default() });
    let (why, line) = complaint(|| _ = loud.open(Guide::PANEL));
    assert!(why.contains("`Chat.shout(…)` is in the middle of a window") && why.contains("if ui.button"), "{why}");
    assert_eq!(line, line_of("I am a guide"));

    let (why, line) = complaint(|| _ = client().open(Guide::PANEL).click("Go"));
    assert!(why.starts_with("there are 2 called \"Go\"") && why.contains(".row(\"Pip\")") && line == line!() - 1, "{line} {why}");
    let (why, _) = complaint(|| _ = client().open(Guide::PANEL).row("Ana").click("Go"));
    assert!(why.starts_with("there is no row with \"Ana\""), "{why}");
    let (why, line) = complaint(|| _ = client().open(Guide::PANEL).row("Pip").click("Shout"));
    assert!(why.starts_with("in the row \"Pip\" there is no button \"Shout\"") && line == line!() - 1, "{line} {why}");
}

#[test]
fn a_row_is_chosen_by_what_is_read_in_it() {
    let mut client = client();
    client.open(Guide::PANEL).row("Leo").click("Go");
    assert_eq!(client.plugin().last.as_deref(), Some("go Leo"));
    let mut window = client.open(Guide::PANEL);
    assert!(window.row("Pip").shows("friend of Pip") && !window.row("Pip").shows("friend of Leo"));
    let story = window.story();
    assert!(story.contains("\n  button \"Shout\"\n"), "{story}");
    assert!(story.contains("together: avatar \"hd-180-1\", text \"Leo\", text \"friend of Leo\", button \"Go\""), "{story}");
}

#[test]
fn a_window_is_drawn_again_as_time_passes() {
    let mut client = client();
    client.open(Guide::PANEL);
    let before = client.plugin().drawings;
    client.wait(Duration::from_secs(2));
    assert!((8..=10).contains(&(client.plugin().drawings - before)));
}

#[test]
fn a_cancelled_event_does_not_reach_the_parts() {
    let mut client = client();
    client.walk((1, 1));
    client.command("home");
    assert_eq!(client.plugin().pedometer.steps, 2);
    assert!(client.did(|| Me.walk((0, 0))));
}

#[test]
fn what_the_plugin_does_goes_through_its_own_events() {
    let mut client = Client::with(Guide { is_still: true, ..Guide::default() });
    client.command("both");
    assert!(!client.did(|| Me.walk((0, 0))));
    assert_eq!((client.plugin().pedometer.steps, client.plugin().pages.as_slice()), (0, &[Page::Inventory][..]));
}

#[test]
fn a_click_selects_and_opens_what_is_about_it() {
    let mut client = client();
    client.is_here("Pip");
    client.has_friend("Leo");
    client.is_here("Leo");
    assert!(!client.draws("Chosen") && !client.is_open(Guide::CARD));
    client.click("Pip");
    assert!(client.draws("Chosen") && client.is_open(Guide::CARD));
    client.click("Leo");
    assert!(client.open(Guide::CARD).shows("card of Leo"));
    client.click_tile((2, 2));
    assert!(!client.draws("Chosen") && !client.is_open(Guide::CARD));
}

#[test]
fn the_marks_are_told_in_a_line_each() {
    let mut client = client();
    client.is_here("Pip");
    client.click("Pip");
    let marks = client.over_the_room();
    assert_eq!(marks, "There is:\n  over Pip: text \"Chosen\"\n  on (4, 7): floor painted #CC0000");
}

#[test]
fn the_same_room_has_the_same_number() {
    let mut client = client();
    let cave = client.enter_room("The cave").id;
    let mill = client.enter_room("The mill").id;
    assert_eq!((client.enter_room("The cave").id, cave == mill), (cave, false));
}

#[test]
fn files_keys_and_the_clipboard_are_those_of_the_client() {
    let mut client = client();
    client.command("save a b.json");
    assert_eq!(client.plugin().last.as_deref(), Some("false"));
    client.command("save a.json");
    assert_eq!(client.plugin().last.as_deref(), Some("true"));
    client.press_with(Modifier::Ctrl, Key::B);
    assert_eq!(client.plugin().last.as_deref(), Some("true false"));
    client.copies("hd-180-1");
    client.open(Guide::PANEL).click("Paste");
    assert_eq!(client.plugin().last.as_deref(), Some("hd-180-1"));
}

#[test]
fn a_part_shares_only_what_is_its_own() {
    let mut guide = Guide { notes: vec!["secret".into()], ..Guide::default() };
    guide.dress.of = "Leo".into();
    let text = guide.dress.settings();
    assert!(text.contains("Leo") && !text.contains("secret"));
    guide.dress.forget_settings();
    assert_eq!(guide.dress.of, "Pip");
    assert!(guide.dress.use_settings(&text) && !guide.dress.use_settings(&guide.settings()));
    assert_eq!((guide.dress.of.as_str(), guide.notes.len()), ("Leo", 1));
}
