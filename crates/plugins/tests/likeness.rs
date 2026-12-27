use std::process::Command;

use plugins::prelude::*;
use plugins::testing::Client;

#[plugin]
struct Clerk {
    #[skip]
    story: Vec<String>,
    #[skip]
    seen: Vec<i32>,
    #[skip]
    is_broken: bool,
}

impl Clerk {
    fn note(&mut self, what: &str) {
        self.story.push(what.to_owned());
    }
}

#[events]
impl Events for Clerk {
    fn started(&mut self, _: &Started) {
        self.note("started");
    }

    fn settings_changed(&mut self) {
        self.note("settings");
    }

    fn room_entered(&mut self, _: &RoomEntered) {
        self.note("room");
    }

    fn user_entered(&mut self, user: &User) {
        self.seen.push(user.id);
    }

    fn chat(&mut self, line: &mut Line) {
        if line.voice == Voice::Whisper {
            self.note(&line.text);
        }
        if line.contains("echo") {
            Chat.say("echo");
        }
    }

    fn web_page(&mut self, page: &WebPage) {
        self.note(&page.text().unwrap_or_else(|| "nothing".to_owned()));
    }

    fn web_reply(&mut self, reply: &WebReply) {
        let wait = reply.header("Retry-After").unwrap_or("-");
        self.note(&format!("{} {} {} {}", reply.tag, reply.status, wait, reply.text()));
    }
}

#[actions]
impl Clerk {
    #[every(Duration::from_secs(10))]
    fn tick(&mut self) {
        self.note("tick");
    }

    /// Opens the desk.
    #[window("Desk")]
    #[command("desk")]
    fn panel(&mut self, ui: &mut Ui) {
        let first = if self.is_broken { self.story[1_000].clone() } else { "Closed".to_owned() };
        ui.text(first);
        if ui.button("Ring").clicked() {
            Sound::Respect.play();
        }
    }

    #[command("break")]
    fn break_it(&mut self) {
        self.is_broken = true;
    }

    /// Rings after some minutes.
    #[command("bell")]
    fn bell(&mut self, minutes: u8, name: Option<String>) {
        self.note(&format!("{minutes} {name:?}"));
    }

    #[command("ask")]
    fn ask(&mut self) {
        Web.ask("https://example.com/prices");
        Chat.notice("Closed");
    }

    #[command("post")]
    fn post(&mut self) {
        Web.request(&Request::post("https://example.com/notes").query("wait", "true").json(&[1, 2]).tag("first"));
    }

    #[command("spin")]
    fn spin(&mut self) {
        while self.story.len() < usize::MAX {
            std::hint::black_box(&self.story);
        }
    }

    #[command("nag")]
    fn nag(&mut self) {
        while !Users.all().is_empty() {}
    }
}

fn clerk() -> Client<Clerk> {
    Client::with(Clerk::default())
}

fn why(run: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let panic = std::panic::catch_unwind(run).expect_err("it has to fail");
    let text = panic.downcast_ref::<String>().cloned();
    text.or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned())).unwrap_or_default()
}

#[test]
fn a_plugin_starts_in_the_same_order() {
    let mut client = clerk();
    assert_eq!(client.plugin().story, ["started", "settings", "room", "tick"]);
    client.wait(Duration::from_secs(10));
    assert_eq!(client.plugin().story.len(), 5);
}

#[test]
fn the_same_name_is_the_same_person() {
    let mut client = clerk();
    let first = client.enters("Pip");
    client.leaves("Pip");
    client.enters("pip");
    assert_eq!(client.plugin().seen, [first.id, first.id]);
    assert_eq!(client.has_friend("Pip").id, first.id);
    assert_ne!(client.enters("Ona").id, first.id);
}

#[test]
fn a_window_that_breaks_fails_when_it_is_opened_and_while_it_is_open() {
    let open = || {
        let mut client = clerk();
        client.command("break");
        client.open(Clerk::PANEL);
    };
    assert!(why(open).contains("index out of bounds"));
    let later = || {
        let mut client = clerk();
        client.command("desk");
        client.command("break");
    };
    assert!(why(later).contains("index out of bounds"));
}

#[test]
fn a_command_that_does_not_run_says_how_it_is_written() {
    assert!(why(|| clerk().command("bell")).ends_with("`bell` did not run: write it as `:bell <minutes> [name]`"));
    let wrong = why(|| clerk().command("bell 300"));
    assert!(wrong.ends_with("\"300\" is not a whole number from 0 to 255. Write it as `:bell <minutes> [name]`"), "{wrong}");
}

#[test]
fn somebody_whispers() {
    let mut client = clerk();
    client.whispers("Pip", "psst");
    assert_eq!(client.plugin().story.last().map(String::as_str), Some("psst"));
}

#[test]
fn a_plugin_that_answers_itself_is_found() {
    assert!(why(|| _ = clerk().says("Pip", "echo")).starts_with("the plugin answers itself without end"));
}

#[test]
fn a_page_answers_only_when_it_was_asked() {
    let mut client = clerk();
    client.command("ask");
    client.page_answers("https://example.com/prices", "[1]");
    assert_eq!(client.plugin().story.last().map(String::as_str), Some("[1]"));
    let twice = why(std::panic::AssertUnwindSafe(|| client.page_refuses("https://example.com/prices", 404)));
    assert!(twice.ends_with("It waits for nothing"), "{twice}");
}

#[test]
fn a_request_hears_the_whole_reply() {
    let mut client = clerk();
    client.command("post");
    let sent = Request::post("https://example.com/notes").query("wait", "true").json(&[1, 2]).tag("first");
    assert!(client.did(|| Web.request(&sent)));
    let headers = vec![("retry-after".to_owned(), "2".to_owned())];
    client.page_replies("https://example.com/notes", WebReply { status: 429, headers, body: b"slow".to_vec(), ..WebReply::default() });
    assert_eq!(client.plugin().story.last().map(String::as_str), Some("first 429 2 slow"));
}

#[test]
fn everything_is_in_the_language_of_the_hotel() {
    let mut client = clerk();
    client.hotel_speaks("es");
    client.command("ask");
    assert!(client.did(|| Chat.notice("Cerrado")) && client.did(|| Chat.notice("Closed")));
    assert!(client.open(Clerk::PANEL).click("Llamar").shows("Cerrado"));
    assert!(client.commands().contains(&":bell <minutos> [name]  Suena al cabo de unos minutos.".to_owned()));
    let unknown = why(|| clerk().hotel_speaks("xx"));
    assert!(unknown.starts_with("no hotel speaks \"xx\": there are de, en, es"), "{unknown}");
}

#[test]
fn asking_without_end_is_stopped() {
    let nagged = why(|| clerk().command("nag"));
    assert_eq!(nagged, "`nag` asks the client for more than 10000 things in one go: the client would pause the plugin");
}

#[test]
#[ignore = "it never ends: `a_loop_without_end_is_stopped` runs it apart"]
fn endless() {
    clerk().command("spin");
}

#[test]
fn a_loop_without_end_is_stopped() {
    let own = std::env::current_exe().expect("these tests");
    let output = Command::new(own).args(["--ignored", "--exact", "endless"]).output().expect("the tests run");
    let told = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(told.contains("test endless fails: `spin` has not ended in 5 seconds: look for a loop"), "{told}");
}
