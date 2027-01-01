# Plugins

A plugin adds something to the client or changes what it does. You write it in Rust. It lives in one folder, and
deleting that folder deletes all of it.

This is a whole plugin:

```rust
use plugins::prelude::*;

#[plugin]
struct Butler {
    stand_still: bool,
    word: String,
}

#[events]
impl Events for Butler {
    fn walk(&mut self, step: &mut Walk) {
        if self.stand_still {
            step.cancel();
        }
    }

    fn chat(&mut self, line: &mut Line) {
        if !self.word.is_empty() && line.contains(&self.word) {
            Sound::CuckooClock.play();
        }
    }
}

#[actions]
impl Butler {
    /// Stops walking, or walks again.
    #[key(Key::F6)]
    #[command("still")]
    fn toggle_still(&mut self) {
        self.stand_still = !self.stand_still;
    }

    /// Opens the window of the butler.
    #[window("Butler", width = 320)]
    #[command("butler")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Stand still", &mut self.stand_still);
        ui.input("Ring when they say", &mut self.word);
    }
}
```

It has three parts, and so does every other plugin:

- The **struct** is what the plugin remembers. Its fields are saved on their own.
- **`#[events]`** is what it listens to. Here: you are about to walk, and somebody said something.
- **`#[actions]`** is where it appears. Here: a key, two commands of the chat and a window.

Everything else is found by writing a name and a dot. `Me.`, `Room.` and `Chat.` list what you can ask of the client.
`Sound::`, `Key::` and `Bubble::` list what there is to choose from.

## Start here

1. [Your first plugin](plugins/first-plugin.md): from nothing to seeing it work.
2. [Recipes](plugins/recipes.md): "I want to…", each one with its code.

## Will I be banned for this?

Nobody can promise that you will not. This is what is known:

- For the hotel, what your plugin does is done by you. If it walks, speaks or uses a furni, it is as if you had done it by
  hand, and you answer for it.
- What only changes your screen is not sent to anybody: a light, a hidden avatar, a line over the room, a window, a sound.
- The client leaves out what you could not do by hand, and [slows down](plugins/limits.md#limits) a plugin that sends too
  much. That protects you from a mistake. It does not make something allowed.
- What brings the most trouble is what plays for you or bothers others: repeating clicks or messages, going on while you are
  away, flooding the chat. A plugin that repeats things in your name needs the permission
  [`automation`](plugins/asking.md#in-the-name-of-the-player), and you read it before installing it.

The rules are those of the hotel. Read them there when you are not sure.

## Guide

| Chapter | What it answers |
|---|---|
| [Events](plugins/events.md) | How do I know that something happens? How do I stop it or change it? |
| [Places](plugins/places.md) | How do I add a key, a command, a menu entry, an icon or a window? |
| [Windows](plugins/windows.md) | Which controls are there, and how do I arrange them? |
| [Settings and files](plugins/settings.md) | What is saved, and where? |
| [The room](plugins/room.md) | How do I find users and furni, change how they look and draw over them? |
| [Asking and waiting](plugins/asking.md) | How do I ask for something that takes a while? How do I make a timer? |
| [Images, languages and views](plugins/assets.md) | How do I use my own pictures, translate my texts and draw a window with HTML? |
| [The web and the clipboard](plugins/web.md) | How do I read a page or send something to one? |
| [An AI in your plugin](plugins/ai.md) | How do I ask an AI something, and let it use my plugin? |
| [Messages](plugins/messages.md) | How do I reach what the rest of the API does not? |
| [Permissions and limits](plugins/limits.md) | What does the player have to accept? How much can a plugin do? |
| [Trying and testing](plugins/trying.md) | How do I make things happen without waiting for them? How do I test it? |
| [When something fails](plugins/problems.md) | Why does it not compile, not start or stop? |
| [A big plugin](plugins/parts.md) | How do I split a plugin that does many things? |
| [Publishing](plugins/publishing.md) | How do I share it and update it? |

[Reference](plugins/reference.md) has every call, event, place, choice and permission.

[How it is built inside](plugins/inside.md) is for those who work on the client, not for authors.

## How the examples are written

An example with `#[plugin]` is whole: paste it in `src/lib.rs`, under `use plugins::prelude::*;`.

The short ones are pieces. One that starts with a place, such as `#[key(…)]`, goes inside `#[actions] impl …`. One that
starts with an event, such as `fn walk`, goes inside `#[events] impl Events for …`. The rest are lines of a method.
