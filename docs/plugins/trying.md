# Trying and testing

## In the client

```
cargo plugin dev
```

The client opens in a demo room with your plugin in it. It is never the real hotel, and nothing you do there counts.

Save a file and the plugin is loaded again. Its settings and its open windows stay. If the new version does not build,
or breaks while it starts, the client goes on with the last one that worked and shows what to fix.

From a folder with several plugins, it tries all of them. Close the client to finish.

`cargo plugin dev --language es` opens it in the Spanish hotel, with [your translations](assets.md#languages).
`cargo plugin --help` lists everything the tool can do, and `cargo plugin shot --help` explains one order.

## Making things happen

The demo hotel does what you ask of it. Write in the terminal, or in the chat with `:try` in front:

```
enter Pip
say Pip hello
gift throne
:night-light
```

A line that starts with `:` is a command of the chat, such as one of yours.

| | |
|---|---|
| `enter Pip`, `leave Pip` | somebody comes or goes |
| `say Pip hello`, `shout Pip hello`, `whisper Pip hello` | they speak |
| `click Pip`, `select throne` | you click on somebody or on a furni, or only see its information |
| `dance Pip`, `sleep Pip`, `hold Pip`, `dress Pip`, `rename Pip Leo` | they do something |
| `furni throne`, `change`, `remove` | a furni appears, changes its state, goes away |
| `online Alma`, `offline Alma`, `message Alma hello` | a friend of yours |
| `gift throne`, `pay 50`, `badge` | you receive something |
| `quiz`, `vote Pip`, `endquiz`, `poll` | a question to the whole room and its answers, a poll |
| `trade`, `alert`, `moderator`, `notice` | a trade, an alert of the hotel, something a moderator says, a notification |

These are the usual ones. [The demo hotel](reference/demo-hotel.md) has all of them, with the event each one wakes, and the
developer window has them as buttons. Somebody who is not in the room comes in first: `say Nico hi` is enough.
The same name is always the same person, with the same `user.id`, also when they leave and come back.

Alma answers when you say her name. A friend answers your first message and nothing more: write `message Alma hello`
when you want another one.

## The developer window

Write `:dev` in the chat. It has three pages:

- **What happens**: each event your plugin hears, each method that runs, each call it makes with its answer, and how
  long it took. A filter leaves only what you look for.
- **Make it happen**: how to cause each event your plugin listens to. Many are one button.
- **Plugins**: how much time and memory each one takes, and a catalogue of every sound, key and bubble with its name.

It needs Developer mode, which `cargo plugin dev` turns on. If you open the client yourself, turn it on at the end of the
options of the plugin window.

## Writing a line

`log!` writes in the terminal and in the developer window. It is written like `format!`:

```rust
fn walk(&mut self, step: &mut Walk) {
    log!("walking to {}", step.tile);
}
```

A player does not see it.

## Tests

A test runs your plugin with a pretend client, in an instant and without opening anything:

```rust
#[plugin]
struct Statue {
    is_still: bool,
}

#[events]
impl Events for Statue {
    fn walk(&mut self, step: &mut Walk) {
        if self.is_still {
            step.cancel();
            Chat.notice("Not now");
        }
    }
}

#[actions]
impl Statue {
    /// Stops walking, or walks again.
    #[command("still")]
    fn toggle(&mut self) {
        self.is_still = !self.is_still;
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn a_statue_does_not_walk() {
        let mut client = Client::with(Statue::default());
        assert!(!client.walk((4, 7)).is_cancelled());

        client.command("still");
        assert!(client.walk((4, 7)).is_cancelled());
        assert!(client.did(|| Chat.notice("Not now")));
    }
}
```

Run them with `cargo plugin test`.

A test has three steps. Say what there is, make something happen, and ask what the plugin did.

| Say what there is | Make it happen | Ask |
|---|---|---|
| `client.is_here("Pip")` | `client.enters("Pip")` | `client.did(…)` |
| `client.has_friend("Alma")` | `client.says("Pip", "hello")` or `client.click("Pip")` | `client.plugin().is_still` |
| `client.has_furni("throne")` | `client.command("clone Pip")` | `client.draws("Friend")` |
| `client.has(50, Currency::Credits)` | `client.press(Key::F6)` | `client.question()` |
| `client.room_has("throne")` | `client.choose("Copy the look", "Pip")` | `client.menu_of("Pip")` |

- `client.did(|| …)` takes the same line your plugin has. When the test fails there, it shows what the
  plugin did.
- `client.click("Pip")` selects them as a player does, so `Users.selected()` answers and the boxes about them open.
- `client.over_the_room()` is what your overlay draws, one mark in each line.
- `client.room_is_mine()` makes the room yours, and `client.change_room(|room| room.name = "The cave".into())` changes what is
  known of it. `client.change_user("Pip", |user| user.is_friend = true)` does it with somebody, or with you: you are `"Me"`.
- For data of your own, name only what matters: `RoomInfo { name: "The cave".into(), ..Default::default() }`.
- `client.wait(Duration::from_secs(60))` lets a minute pass at once, with your timers in it, and draws again what is open. What
  is under `#[every]` has already run once when the plugin started.
- `client.enter_room("The cave")` goes to another room. The same name is always the same one.
- `client.is_in_the_club(Club::Vip)` and `client.copies("a text")` are for what needs the club or the clipboard.
- `client.whispers("Pip", "psst")` and `client.shouts(…)` are the other voices.
- `client.page_answers("https://example.com/prices", "[1, 2]")` answers a page the plugin asked for.
  `client.page_refuses(…, 404)` and `client.page_fails(…)` are the other two things that can happen.
- `client.hotel_speaks("es")` shows everything with your translations from then on. The things of a window are then
  named in Spanish too: `client.open(Lamp::PANEL).toggle("Encendida")`.
- `client.restart()` closes the client and opens it again, to see what was saved.
- `client.happens(…)` is for any event without a method of its own.
- `client.when(|| Hotel.online(), Some(100))` says what a call answers, when the pretend client does not know it.

A window is used by what the player reads in it:

```rust
#[plugin]
struct Lamp {
    is_on: bool,
    #[default(80)]
    light: u8,
}

#[actions]
impl Lamp {
    #[window("Lamp")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("On", &mut self.is_on);
        ui.slider("Light", &mut self.light, 0..=100);
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn the_window_changes_the_lamp() {
        let mut client = Client::with(Lamp::default());
        client.open(Lamp::PANEL).toggle("On").slide("Light", 20);
        assert!(client.plugin().is_on);
        assert_eq!(client.plugin().light, 20);
    }
}
```

A field without a label is found by its placeholder, and a row that is clicked whole by its first text. When there are
several with the same name, say in which row, by something that is read in it:

```rust
#[plugin]
struct Guests {
    #[default(vec!["Pip".into(), "Leo".into()])]
    names: Vec<String>,
}

#[actions]
impl Guests {
    /// Opens the list of guests.
    #[window("Guests")]
    #[command("guests")]
    fn panel(&mut self, ui: &mut Ui) {
        let mut gone = None;
        for name in &self.names {
            ui.id(name, |ui| {
                ui.row(|ui| {
                    ui.text(name);
                    if ui.link("Remove").clicked() {
                        gone = Some(name.clone());
                    }
                })
            });
        }
        self.names.retain(|name| Some(name) != gone.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn only_that_guest_goes_away() {
        let mut client = Client::with(Guests::default());
        client.open(Guests::PANEL).row("Pip").click("Remove");
        assert_eq!(client.plugin().names, ["Leo"]);
    }
}
```

The pretend client does what the real one does, in the same order. A window that breaks makes its test fail when it is
opened, and also later, while it is open. A method that does not end makes the tests stop, and they say which one it is.
What your plugin does goes through its own events too: a `Me.walk` that your `walk` cancels does not happen, and a plugin
that answers itself for ever is found here.

### Looking inside

`println!("{}", window.story())` writes everything there is in the window, with what is in the same row together, and
`client.done()` is all that the plugin did. Rust only shows what a test writes when it fails. To read it always:

```
cargo plugin test -- --nocapture
```

What goes behind `--` is for the tests of Rust. `cargo plugin test rings` runs only those with `rings` in their name.

The [reference](reference/testing.md) has everything the pretend client can do.

## A picture

```
cargo plugin shot
cargo plugin shot "enter Pip" ":night-light" --to night.png
```

The first one takes a picture of the window of your plugin. The second one does those things in the demo room and takes a
picture of all of it.

| | |
|---|---|
| `--window options` | the window or the panel, by the name of its method |
| `--tab "Room"` | the tab that is open, by its title. Twice for one inside another |
| `--after 5` | waits five seconds before the picture, for what takes time |
| `--language es` | the language of the hotel |
| `--to night.png` | where to leave it |

A panel of a user or a furni is shown over somebody of the room. To choose whom:
`cargo plugin shot --window card "enter Pip" "select Pip"`.

Each picture starts with the first settings of the plugin. `--keep` goes on with those of the last picture.

There is no picture, and the order fails, when the plugin breaks or when it is asked for a window, a tab, a command or
something of the demo hotel that does not exist.
