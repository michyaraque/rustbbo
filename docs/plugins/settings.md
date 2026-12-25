# Settings and files

## Settings

The fields of the `#[plugin]` struct are its settings:

```rust
#[plugin]
struct NightLight {
    is_on: bool,
    #[default(90)]
    brightness: u8,
    #[default("Good night")]
    words: String,
    #[default(Color::BLUE)]
    color: Color,
    visits: Vec<String>,
    #[skip]
    clicks: u32,
}
```

They are saved about a second after they change, and they come back when the plugin starts. You never save them.

- A field starts empty: `false`, `0`, no text, an empty list.
- `#[default(…)]` gives it another first value.
- `#[skip]` does not save it. Use it for what only makes sense now, such as a timer or who is selected.

A field can be a number, a `bool`, a `String`, a `Color`, any enum of the client, an `Option`, a `Vec`, a `BTreeMap`…
Most things the client gives you can be saved too, such as a `Look` or a `Tile`.

An enum of your own needs `Choice`:

```rust
#[derive(Clone, Copy, Default, PartialEq, Choice)]
enum Mood {
    #[default]
    Calm,
    Party,
}

#[plugin]
struct Lights {
    mood: Mood,
}
```

A struct of your own needs `#[saved]`:

```rust
#[saved]
struct Costume {
    name: String,
    look: Look,
}

#[plugin]
struct Closet {
    costumes: Vec<Costume>,
}
```

It has a first value, `Costume::default()`, and its fields take `#[default(…)]` and `#[skip]` like those of the plugin.
You can add a field in a later version, or take one away: what the player had saved stays, and the new field has its first
value.

### Tables

A `BTreeMap` keeps something for each user, each day or each tile. The first type is the key, and it can be a number, a
`bool`, a `String`, a `Day`, a `Tile`, a `Color`, a `Look`, the `FurniId` of a furni, any enum of the client, or a few of
them together, such as `(Day, i32)`. This is the best of each day:

```rust
use std::collections::BTreeMap;

#[plugin]
struct Record {
    clicks: u32,
    best: BTreeMap<Day, u32>,
}

#[actions]
impl Record {
    /// Clicks once.
    #[command("click")]
    fn click(&mut self) {
        self.clicks += 1;
        let best = self.best.entry(Clock.today()).or_default();
        *best = self.clicks.max(*best);
    }
}
```

For somebody, use `user.id`: their name can change. An enum or a struct of your own can be a key too, with
`Eq, PartialOrd, Ord` in a `derive`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Choice)]
enum Side {
    Left,
    Right,
}

#[saved]
#[derive(Eq, PartialOrd, Ord)]
struct Seat {
    row: u32,
}
```

Whatever compiles as a setting is saved whole. What cannot be saved does not compile, and says so.

### A day

For a day, use `Day`. This forgets the visitors of yesterday:

```rust
#[plugin]
struct Doorman {
    day: Day,
    visitors: Vec<String>,
}

#[events]
impl Events for Doorman {
    fn user_entered(&mut self, user: &User) {
        if self.day != Clock.today() {
            self.day = Clock.today();
            self.visitors.clear();
        }
        self.visitors.push(user.name.clone());
    }
}
```

## Doing what they say

What a plugin changes in the client goes away when the plugin stops, so it has to be asked for again when it starts. Write
it once, in `settings_changed`:

```rust
#[plugin]
struct PinkBar {
    is_on: bool,
}

#[events]
impl Events for PinkBar {
    fn settings_changed(&mut self) {
        Theme.bar_color(self.is_on.then_some(Color::PINK));
    }
}

#[actions]
impl PinkBar {
    /// Paints the bottom bar pink, or leaves it as always.
    #[command("pink")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }
}
```

It runs when the plugin starts, and after a key, a command, a window or an event has changed a field that is saved. When
nothing changed it does not run. A field with `#[skip]` does not count.

## Sharing them

Three calls work with many settings at once:

| | |
|---|---|
| `self.settings()` | all of them as a text |
| `self.use_settings(&text)` | puts them back. It answers `false`, and changes nothing, when the text is not of this plugin |
| `self.forget_settings()` | gives each one its first value |

The text has every field that is saved, without those of `#[skip]`. That may be more than the player wants to give away:
notes about others, a list of names, a message. Keep what can be shared in a [part](parts.md) of its own, and ask that part:

```rust
#[part]
struct Style {
    #[default(Color::BLUE)]
    color: Color,
    size: u8,
}

#[plugin]
struct Album {
    #[part]
    style: Style,
    secrets: Vec<String>,
}

#[actions]
impl Album {
    #[window("Album")]
    #[command("album")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.color("Colour", &mut self.style.color);
        ui.slider("Size", &mut self.style.size, 0..=10);
        if ui.button("Copy my style").clicked() {
            Clipboard.write(&self.style.settings());
        }
        if ui.button("Paste a style").clicked()
            && let Some(text) = Clipboard.read()
            && !self.style.use_settings(&text)
        {
            Chat.notice("That is not a style of this plugin");
        }
        if ui.button("Start again").clicked() {
            self.style.forget_settings();
        }
    }
}
```

`secrets` never leaves the plugin.

## When you change them

You publish a new version with other fields. What the player had saved is not lost:

- A field with the same name keeps its value. If you changed its type it does too, as long as the value fits: a `u8` that
  is now an `i32`, or a number that is now an `Option`.
- A new one starts with its first value. So does one whose value does not fit any more.
- One you removed is forgotten.

When you give a field another name, say the one it had:

```rust
#[plugin]
struct Doorbell {
    #[was("noise")]
    #[default(Sound::Credits)]
    sound: Sound,
}
```

It works on a part and on the fields of a `#[saved]` too. A field that had several names has several `#[was(…)]`.

## The settings of the client

`ClientSetting` has the ones a plugin can turn on and off:

```rust
if !ClientSetting::ClickThroughAvatars.is_on() {
    ClientSetting::ClickThroughAvatars.turn_on();
}
ClientSetting::FollowAvatar.turn_off();
ClientSetting::FollowAvatar.reset();
```

The one of the player is not lost: it comes back with `reset()` and when the plugin stops. If they change it meanwhile in the
settings, theirs wins.

For one avatar and not for all, use `click_through()` and `clickable()`, which are in [The room](room.md#changing-how-you-see-it).

## Files

Settings are written whole every time. For something large, use a file:

```rust
#[plugin]
struct Diary {
    #[skip]
    lines: Vec<String>,
}

#[events]
impl Events for Diary {
    fn room_entered(&mut self, entered: &RoomEntered) {
        if self.lines.is_empty() {
            self.lines = Storage.load("diary.json").unwrap_or_default();
        }
        self.lines.push(entered.room.name.clone());
        Storage.save("diary.json", &self.lines);
    }
}
```

`Storage.save` and `Storage.load` write and read anything that a setting can be. `Storage.read_bytes` and
`Storage.write_bytes` are for bytes as they are.

- A name has letters, numbers, dashes, dots and `_`. There are no folders.
- All the files together can have 8 MB, and there can be 200.
- `save` answers `false` when there is no room or the name is wrong.

## Where it all is

Beside the plugin: `night-light.settings.json` and the folder `night-light.data` next to `night-light.plugin`. When the
player removes the plugin, both go with it. A plugin cannot see the files of another, nor any other file of the computer.
