# Asking and waiting

## What the client knows

The client answers at once what it already knows:

```rust
let diamonds = Currency::Diamonds.amount();
Chat.notice(format!("{diamonds} diamonds"));
```

Where a text goes, anything that can be written goes too: `"hello"`, a `String`, a `format!(…)`, a number such as
`furni.state`, a `Tile` or a `Day`.

In the [reference](reference/calls.md) these are the calls with `->`.

## What the hotel knows

Other things have to be asked to the hotel, and the answer takes a moment. Those calls start with `ask`. The answer
arrives as an event:

```rust
#[plugin]
struct Ages;

#[events]
impl Events for Ages {
    fn profile(&mut self, profile: &Profile) {
        Chat.notice(format!("{} came on {}", profile.name, profile.created));
    }
}

#[actions]
impl Ages {
    #[menu(Menu::User, "Since when?")]
    fn ask(&mut self, user: User) {
        user.ask_profile();
    }
}
```

Your plugin does not stop to wait. It asks in one method and hears the answer in another one, a bit later.

| You ask | It arrives in |
|---|---|
| `user.ask_profile()` | `profile` |
| `user.ask_badges()` | `badges` |
| `Looks.ask_wardrobe()` | `wardrobe` |
| `MyRoom.ask_settings()`, `MyRoom.ask_rights()`, `MyRoom.ask_bans()` | `room_settings`, `room_rights`, `room_bans` |
| `MoodLight.ask()` | `moods` |
| `pet.ask_care()`, `pet.ask_orders()` | `pet_care`, `pet_orders` |
| `Groups.ask_mine()`, `Groups.ask(id)`, `Groups.ask_members(id, page)` | `my_groups`, `group`, `group_members` |
| `Navigator.ask(look_in, "…")`, `Navigator.ask_list(list)` | `found_rooms` |
| `Shop.ask_pages()`, `page.ask_offers()` | `shop_pages`, `shop_offers` |
| `Market.ask(&search)`, `Market.ask_prices("…")`, `Market.ask_sales(state)` | `market_found`, `market_prices`, `market_sales` |
| `Progress.ask_achievements()`, `Progress.ask_quests()`, `Progress.ask_daily_tasks()` | `achievements`, `quests`, `daily_tasks` |
| `Web.ask("https://…")` | `web_page` |
| `Windows.confirm("…")`, `Windows.ask("…", "")` | `answered` |

If you ask for several things of the same kind, the answer says which one it is: `profile.id`, `group.id`, `page.address`.

The hotel may never answer. After half a minute the client stops waiting, and nothing arrives. Do not leave the player
looking at a "wait a moment" for ever.

## The inventory

The inventory is in between. You ask for it as if the client knew it, and the first time the list is empty while it
arrives:

```rust
#[plugin]
struct Thrones;

#[events]
impl Events for Thrones {
    fn inventory_loaded(&mut self, loaded: &InventoryLoaded) {
        if loaded.part == Belongings::Furni {
            Chat.notice(format!("You have {} thrones", Inventory.count("throne")));
        }
    }
}

#[actions]
impl Thrones {
    /// Counts your thrones.
    #[command("thrones")]
    fn count(&mut self) {
        if Inventory.is_loaded(Belongings::Furni) {
            Chat.notice(format!("You have {} thrones", Inventory.count("throne")));
        }
    }
}
```

In a window you can forget about it: the window is drawn again, and the list is there. `Inventory.kinds()` gives your furni
by kinds, with how many you have of each one.

## Timers

`Clock.after` runs something once, later. When it is a method of yours, say which one:

```rust
#[plugin]
struct Bell;

#[events]
impl Events for Bell {
    fn room_entered(&mut self) {
        Clock.after(Duration::from_secs(5), Self::ring);
    }
}

impl Bell {
    fn ring(&mut self) {
        Sound::CuckooClock.play();
    }
}
```

For anything else, write it there. It cannot use `self`, because it runs later: it receives the plugin with another name, such
as `|plugin| plugin.ring()`. In a plugin with [parts](parts.md) say also its type, `|plugin: &mut Self| …`. What it needs
from the method goes with it, with `move`:

```rust
fn user_entered(&mut self, user: &User) {
    let user = user.clone();
    Clock.after(Duration::from_secs(3), move |_: &mut Self| user.whisper("Welcome"));
}
```

When you want to stop it or to know how much is left, keep a `Timer`. It is stopped at first:

```rust
#[plugin]
struct Kettle {
    #[skip]
    timer: Timer,
}

#[actions]
impl Kettle {
    /// Boils the water.
    #[command("kettle")]
    fn boil(&mut self) {
        self.timer.after(Duration::from_mins(3), |_: &mut Self| Sound::CuckooClock.play());
        Self::PANEL.open();
    }

    #[window("Kettle", width = 220)]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(&self.timer).bold();
        if ui.button("Turn it off").clicked() {
            self.timer.stop();
        }
    }
}
```

| | |
|---|---|
| `timer.after(wait, …)` | runs it once |
| `timer.every(period, …)` | runs it again and again |
| `timer.automate(period, …)` | the same, and it can do things [in the name of the player](#in-the-name-of-the-player) |
| `timer.pause()`, `timer.go_on()` | stops the time, and goes on from there |
| `timer.stop()` | it does not run any more |
| `timer.is_running()`, `timer.is_stopped()` | how it is. A paused one is neither |
| `timer.left()`, `timer.progress()` | the time that is left, and how much has passed, from 0 to 1 |

A `Timer` written as a text is the time it has left, such as `2:59`, and a window or an overlay that shows it is drawn
again every second. Starting it again forgets what it was doing. The [recipes](recipes.md#a-timer-in-a-corner) have a
countdown with a pause.

There can be 64 waits at the same time, and the shortest is 50 milliseconds. They are not saved, so give a `Timer`
`#[skip]`. For something that always goes on, [`#[every]`](places.md#every-so-often) is shorter.

### In the name of the player

What goes on by itself can change the screen, play sounds and look at things. To speak, walk, use furni, send messages to the
hotel or do anything else the others notice, begin it with `automate`:

```rust
#[plugin]
struct Host {
    #[skip]
    timer: Timer,
}

#[actions]
impl Host {
    /// Welcomes the room every five minutes, or stops.
    #[command("welcome")]
    fn welcome(&mut self) {
        if self.timer.is_stopped() {
            self.timer.automate(Duration::from_mins(5), |_: &mut Self| Chat.say("Welcome to my room"));
        } else {
            self.timer.stop();
        }
    }
}
```

It needs the permission `automation`, besides the one of what it does, here `speak`. The player reads it before turning the
plugin on. Give a way to stop it, and stop it in `room_left` if it only makes sense in that room.

With `every`, with `#[every]` or with an `after` that begins the next one, those orders are left out. The box "To fix" says
which one, and a test fails on its line. Something done once with `after`, a while after the player asked for it, needs nothing.

Do not wait inside a method, with a loop or a `sleep`. The whole client would wait with you, so it stops the plugin.
