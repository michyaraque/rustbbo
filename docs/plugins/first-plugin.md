# Your first plugin

At the end of this page you have a plugin of your own running in a demo room.

## 1. Install the tools

You need [Rust](https://rustup.rs) and the client. Then, once:

```
rustup target add wasm32-unknown-unknown
cargo install --git https://github.com/michyaraque/rustbbo cargo_plugin
```

The first line lets Rust build for WebAssembly, the kind of program that the client can run closed in a box of its own. The
second one adds the command `cargo plugin`.

## 2. Create it

```
cargo plugin new night-light --author Pip
cd night-light
```

The author is the name players see, so write yours. Next time you can leave it out: the command remembers it.

The name has lower case letters, numbers and dashes. This is what you get:

| | |
|---|---|
| `Cargo.toml` | who the plugin is |
| `src/lib.rs` | its code |
| `images/` | its pictures. `icon.png` is its icon |
| `texts/` | its texts in other languages |
| `README.md` | what it does, for whoever finds it |

## 3. See it

```
cargo plugin dev
```

The client opens in a demo room with the plugin in it. Write `:night-light` in the chat and its window opens. If the
command does not find the client, say once where it is: `cargo plugin dev --client <path of the client>`.

Leave the command running. Each time you save a file it builds the plugin, and the client loads it again without
closing. What the plugin had saved stays.

If you open the client yourself instead, turn on **Developer mode** at the end of the options of the plugin window: what
is for authors only appears with it.

## 4. Change it

Open `src/lib.rs` and put this in the place of everything:

```rust
use plugins::prelude::*;

#[plugin]
struct NightLight {
    is_on: bool,
    #[default(90)]
    brightness: u8,
}

#[events]
impl Events for NightLight {
    fn settings_changed(&mut self) {
        if self.is_on {
            Scenery.light(Color::BLUE, self.brightness);
        } else {
            Scenery.usual_light();
        }
    }
}

#[actions]
impl NightLight {
    /// Turns the night on and off.
    #[key(Key::F6)]
    #[command("night")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }

    /// Opens the window of the light.
    #[window("Night light", width = 300)]
    #[command("night-light")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Night", &mut self.is_on);
        ui.slider("Brightness", &mut self.brightness, 0..=255);
    }
}
```

Save it. The test that was in the file is gone with the rest; [Tests](trying.md#tests) tells how to write yours.

Press F6 in the room: it gets dark and blue. Press it again: the usual light comes back. `:night` does the
same, and `:night-light` opens the window.

What happened here:

- The fields are the settings. They are saved on their own.
- `settings_changed` runs when the plugin starts and each time a field changes, whoever changed it: the key, the command or
  the window. So the light is asked for in one place, and it is as you left it the next time.
- `#[key]` and `#[command]` over a method say when it runs. A method can have as many as you want.
- The line with `///` is what the player reads about the command.
- `panel` draws the window. There is nothing to refresh: [it always shows what is true now](windows.md#it-runs-many-times).
- `ui.toggle` and `ui.slider` show the field you give them, and change it.
- `Scenery` changes how you see the room. Nobody else sees it, and it all goes back when the plugin stops.

## 5. Say who it is

`Cargo.toml` has what the player sees before installing it:

```toml
[package]
name = "night-light"
version = "1.0.0"
edition = "2024"
authors = ["Pip"]
publish = false

[package.metadata.plugin]
icon = "icon.png"
name = { en = "Night light", es = "Luz de noche" }
description = { en = "Makes it night in the room with a key", es = "Hace de noche en la sala con una tecla" }
```

The file you got also has `permissions = ["chat"]`, because the example listened to the chat. Yours does not, so take that line
out: the terminal has already told you.

| | |
|---|---|
| `authors` | who made it: your name in the hotel or the one you want. The list of plugins and its own page show it |
| `name` in `[package]` | its id. It is the name of its file, so do not change it later |
| `version` | raise it with every change you share |
| `icon` | a PNG of `images/`, of 40 by 40 pixels at most. One of 16 by 16 or 20 by 20 is shown twice as large, with sharp pixels |
| `name` and `description` | what the player reads, by language. `en` is needed; the others are up to you |
| `permissions` | what it wants to have access to, such as `["chat", "walk"]`. The night light needs none. You do not have to know them: [the command says which line to write](limits.md#permissions) |

Leave the rest of the file as it was created.

## What next

- [Events](events.md) and [Places](places.md) are the two halves of every plugin.
- [Trying and testing](trying.md) tells how to make things happen in the demo room, and how to write a test.
- [Recipes](recipes.md) has more small plugins to start from.
- [Publishing](publishing.md) tells how to share it.
