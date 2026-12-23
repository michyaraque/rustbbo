# A big plugin

When a plugin does many things, give each one its own file. A **part** is like a small plugin: it has its settings, its
events and its actions.

```rust
#[part]
struct Guard {
    stand_still: bool,
}

#[events]
impl Events for Guard {
    fn walk(&mut self, step: &mut Walk) {
        if self.stand_still {
            step.cancel();
        }
    }
}

#[actions]
impl Guard {
    /// Stops walking, or walks again.
    #[command("still")]
    fn toggle(&mut self) {
        self.stand_still = !self.stand_still;
    }
}

impl Guard {
    fn draw(&mut self, ui: &mut Ui) {
        ui.toggle("Stand still", &mut self.stand_still);
    }
}

#[part]
struct Lamp {
    is_on: bool,
}

#[events]
impl Events for Lamp {
    fn settings_changed(&mut self) {
        if self.is_on { Scenery.light(Color::BLUE, 90) } else { Scenery.usual_light() }
    }
}

impl Lamp {
    fn draw(&mut self, ui: &mut Ui) {
        ui.toggle("Night", &mut self.is_on);
    }
}

#[plugin]
struct Companion {
    #[part]
    guard: Guard,
    #[part]
    lamp: Lamp,
}

#[actions]
impl Companion {
    /// Opens the companion.
    #[window("Companion", width = 400)]
    #[command("companion")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.tab("Protection", |ui| self.guard.draw(ui));
        ui.tab("Room", |ui| self.lamp.draw(ui));
    }
}
```

A struct has only one `#[events]` and one `#[actions]`, and each part has its own.

The plugin only puts its parts together. In your folder each part is a file, such as `src/guard.rs`, and `src/lib.rs` has
`mod guard;`.

Inside a part `Self` is the part, also in `Clock.after` and in a `Timer`.

An event reaches the plugin first and then its parts, in the order they are written. When one of them cancels it, those
who come after do not hear of it: with `guard` before `lamp`, a step that `guard` stops never reaches `lamp`. Put first the
parts that protect.

A part can give [its own settings](settings.md#sharing-them) to share them, without those of the others:
`self.lamp.settings()`.

## Can two plugins talk to each other?

Only with commands. `Chat.run(":still")` runs the command of another plugin as if the player had written it, with whatever
goes after it. It needs the permission to write in the chat, and also those that the other plugin has. There is no answer.

A plugin does not see the settings, the files or the windows of another, and does not know whether it is installed. When two
things need each other, make them two parts of the same plugin.

## What helps in a big one

- **Let the first value of a setting mean "as the client has it"**: `false`, `None`, an empty list. A plugin that has just
  been installed then changes nothing until the player asks for it.
- **Do each thing in one place.** What a setting changes in the client goes in
  [`settings_changed`](settings.md#doing-what-they-say) of its part. The window, the key and the command only change the field.
- **Give a command to everything.** The player can then write it, and other plugins of keys can run it.
- **Open the window on a tab** with `ui.open_tab("Room")`.
- **Test it as a player uses it**: `client.command("still")`, and then `client.walk((4, 5))` is cancelled. See
  [Tests](trying.md#tests).
