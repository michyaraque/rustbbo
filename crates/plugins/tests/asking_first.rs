//! What a method with `#[ask]` or `#[confirm]` receives, and when the player is asked.

use std::collections::BTreeMap;

use plugins::prelude::*;
use plugins::testing::Client;

const QUESTION: &str = "What do you want to remember?";

#[plugin]
struct Notebook {
    notes: BTreeMap<String, String>,
    cups: u8,
}

#[actions]
impl Notebook {
    #[menu(Menu::User, "Write a note")]
    #[command("note")]
    #[ask("What do you want to remember?")]
    fn note(&mut self, user: User, text: String) {
        self.notes.insert(user.name, text);
    }

    #[menu(Menu::User, "Make tea")]
    #[command("tea")]
    #[ask("How many cups?")]
    #[confirm("Is the water hot?")]
    fn tea(&mut self, _friend: User, cups: u8) {
        self.cups = cups;
    }
}

fn notebook() -> Client<Notebook> {
    let mut client = Client::with(Notebook::default());
    client.is_here("Pip");
    client
}

fn note_of(client: &Client<Notebook>) -> Option<&str> {
    client.plugin().notes.get("Pip").map(String::as_str)
}

#[test]
fn only_the_user_was_given_so_the_text_is_asked_for() {
    for start in
        [|client: &mut Client<Notebook>| client.choose("Write a note", "Pip"), |client: &mut Client<Notebook>| client.command("note Pip")]
    {
        let mut client = notebook();
        start(&mut client);
        assert_eq!((client.question().as_deref(), note_of(&client)), (Some(QUESTION), None));
        client.reply("sells thrones");
        assert_eq!((client.question(), note_of(&client)), (None, Some("sells thrones")));
    }
}

#[test]
fn nothing_is_asked_when_both_were_written_or_when_the_player_says_no() {
    let mut client = notebook();
    client.command("note Pip sells thrones");
    assert_eq!((client.question(), note_of(&client)), (None, Some("sells thrones")));
    client.command("note Pip");
    client.say_no();
    assert_eq!((client.question(), note_of(&client)), (None, Some("sells thrones")));
}

#[test]
#[should_panic(expected = "\"Alma\" is not somebody of the room")]
fn a_user_who_is_not_here_is_said_before_asking() {
    notebook().command("note Alma");
}

#[test]
fn it_asks_for_what_is_missing_and_then_whether_they_are_sure() {
    let mut client = notebook();
    client.choose("Make tea", "Pip");
    client.reply("3");
    assert_eq!((client.question().as_deref(), client.plugin().cups), (Some("Is the water hot?"), 0));
    client.say_yes();
    assert_eq!((client.question(), client.plugin().cups), (None, 3));
    client.command("tea Pip 4");
    client.say_yes();
    assert_eq!(client.plugin().cups, 4);
}
