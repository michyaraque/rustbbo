# Recipes

Each one is a whole plugin. Paste it in `src/lib.rs`, under `use plugins::prelude::*;`, and take what you need.
Many ask the player for some [permission](limits.md#permissions): `cargo plugin dev` says the line to write in `Cargo.toml`.

- **You**: [stay still](#stay-still) · [do not turn around](#do-not-turn-around) · [copy a look](#copy-a-look) ·
  [keep looks by name](#keep-looks-by-name)
- **Chat**: [ring when they say a word](#ring-when-they-say-a-word) · [colour what my friends say](#colour-what-my-friends-say) ·
  [speak with another bubble](#speak-with-another-bubble) · [quiet the bots](#quiet-the-bots) ·
  [say something with a key](#say-something-with-a-key) · [roll a dice](#roll-a-dice)
- **People**: [know when a friend comes](#know-when-a-friend-comes) · [hide everybody](#hide-everybody) ·
  [hide those dressed the same](#hide-those-dressed-the-same) · [add something to the menu of a user](#add-something-to-the-menu-of-a-user) ·
  [see who has come](#see-who-has-come) · [remember something about somebody](#remember-something-about-somebody)
- **Room**: [change the light and the background](#change-the-light-and-the-background) ·
  [show numbers over the furni](#show-numbers-over-the-furni) · [use furni with one click](#use-furni-with-one-click) ·
  [click what is behind](#click-what-is-behind) · [try a furni before having it](#try-a-furni-before-having-it) ·
  [count the furni](#count-the-furni) · [remember the rooms I visit](#remember-the-rooms-i-visit) ·
  [close my room with a key](#close-my-room-with-a-key) · [another light at night](#another-light-at-night) ·
  [give an order to all my pets](#give-an-order-to-all-my-pets) · [look for a furni I have](#look-for-a-furni-i-have)
- **Client**: [a timer in a corner](#a-timer-in-a-corner) · [change the colour of the windows](#change-the-colour-of-the-windows) ·
  [fewer notifications](#fewer-notifications) · [leave crowded rooms out of the navigator](#leave-crowded-rooms-out-of-the-navigator) ·
  [no trades](#no-trades) · [no polls](#no-polls) · [spare the computer](#spare-the-computer) ·
  [know what a furni costs](#know-what-a-furni-costs) · [read a page of the web](#read-a-page-of-the-web) ·
  [speak the language of the player](#speak-the-language-of-the-player) ·
  [undo in the editor of the floor](#undo-in-the-editor-of-the-floor) ·
  [draw the floor in a window of yours](#draw-the-floor-in-a-window-of-yours) ·
  [a window like the one of the client](#a-window-like-the-one-of-the-client) ·
  [a bar with slots](#a-bar-with-slots) · [a chart](#a-chart)

## Stay still

```rust
#[plugin]
struct Statue {
    is_on: bool,
}

#[events]
impl Events for Statue {
    fn walk(&mut self, step: &mut Walk) {
        if self.is_on {
            step.cancel();
        }
    }
}

#[actions]
impl Statue {
    /// Stops walking, or walks again.
    #[key(Key::F6)]
    #[command("still")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
        Chat.notice(if self.is_on { "Still" } else { "You can walk" });
    }
}
```

## Do not turn around

When you click somebody, your avatar turns to look at them. Not with this:

```rust
#[plugin]
struct Focused;

#[events]
impl Events for Focused {
    fn turn(&mut self, turn: &mut Turn) {
        turn.cancel();
    }
}
```

## Copy a look

```rust
#[plugin]
struct Mirror;

#[actions]
impl Mirror {
    /// Dresses you like somebody of the room.
    #[menu(Menu::User, "Copy the look")]
    #[command("copy")]
    fn copy(&mut self, user: User) {
        user.copy_look();
    }

    /// Takes only the hair of somebody.
    #[command("hair")]
    fn copy_hair(&mut self, user: User) {
        let Some(me) = Me.about() else { return };
        let mut look = me.look;
        look.take_from(&user.look, &[LookPart::Hair]);
        Me.wear(&look);
    }
}
```

The hotel leaves out the clothes you do not have.

## Keep looks by name

`:keep beach` keeps what you wear, and `:dress beach` puts it on again.

```rust
use std::collections::BTreeMap;

#[plugin]
struct Closet {
    looks: BTreeMap<String, Look>,
}

#[actions]
impl Closet {
    /// Keeps what you wear with a name.
    #[command("keep")]
    #[ask("What is it called?")]
    fn keep(&mut self, name: String) {
        if let Some(me) = Me.about() {
            self.looks.insert(name, me.look);
        }
    }

    /// Puts on one of the looks you kept.
    #[command("dress")]
    fn dress(&mut self, name: String) {
        match self.looks.get(&name) {
            Some(look) => Me.wear(look),
            None => Chat.notice(format!("You have no look called {name}")),
        }
    }
}
```

## Ring when they say a word

```rust
#[plugin]
struct Alarm {
    word: String,
    #[default(Sound::CuckooClock)]
    sound: Sound,
}

#[events]
impl Events for Alarm {
    fn chat(&mut self, line: &mut Line) {
        if !line.is_mine && !self.word.is_empty() && line.contains(&self.word) {
            self.sound.play();
        }
    }
}

#[actions]
impl Alarm {
    /// Chooses the word and the sound.
    #[window("Alarm", width = 260)]
    #[command("alarm")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.input("Word", &mut self.word);
        ui.choice("Sound", &mut self.sound);
    }
}
```

## Colour what my friends say

```rust
#[plugin]
struct Highlighter {
    #[default(Color::BLUE)]
    color: Color,
}

#[events]
impl Events for Highlighter {
    fn chat(&mut self, line: &mut Line) {
        if line.user.as_ref().is_some_and(|user| user.is_friend) {
            line.text_color = Some(self.color);
        }
    }
}

#[actions]
impl Highlighter {
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.color("Colour of your friends", &mut self.color);
    }
}
```

`line.bubble = Bubble::Hearts` changes the whole bubble instead.

## Speak with another bubble

```rust
#[plugin]
struct Stormy;

#[events]
impl Events for Stormy {
    fn speak(&mut self, speech: &mut Speech) {
        if speech.voice == Voice::Shout {
            speech.bubble = Bubble::Storm;
        }
    }
}
```

The others only see it if the bubble is one of yours. `Chat.my_bubbles()` lists them.

## Quiet the bots

```rust
#[plugin]
struct Quiet {
    #[skip]
    is_on: bool,
}

#[actions]
impl Quiet {
    /// Hides what bots and pets say, or shows it again.
    #[command("quiet")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
        for speaker in [Speaker::Bot, Speaker::Pet] {
            if self.is_on { Chat.hide_bubbles_of(speaker) } else { Chat.show_bubbles_of(speaker) }
        }
    }
}
```

What they say is still in the history. To hide only one, use `Chat.hide_bubbles_of_user("Name")`.

## Click a word of the chat

```rust
#[plugin]
struct Numbers;

#[events]
impl Events for Numbers {
    fn text_shown(&mut self, text: &mut ShownText) {
        for (at, word) in text.words() {
            if word.parse::<u32>().is_ok() {
                text.make_clickable(at, WordLook::Plain);
            }
        }
    }

    fn words_clicked(&mut self, click: &WordsClicked) {
        Clipboard.write(&click.words);
    }
}
```

It works wherever people write: bubbles, notes, mottos, descriptions, forums… `text.place` says where and `text.name` who. For
the private messages write `message_shown` too, which has its own permission. The words light up under the pointer.

Choose how they look: `WordLook::Underlined` underlines them always, and what `make_clickable` gives back takes a colour and a
tip: `text.make_clickable(at, WordLook::Underlined).color(Color::BLUE).tip("Copies it")`. A part of a word is
`at.start + 1..at.end`.

## Say something with a key

```rust
#[plugin]
struct Greeting {
    #[default("Hello, everybody")]
    words: String,
}

#[actions]
impl Greeting {
    #[key(Key::F7)]
    fn greet(&mut self) {
        Chat.run(&self.words);
    }

    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.input("What F7 says", &mut self.words).longest(100);
    }
}
```

`Chat.run` does what writing it would do, so the player can also put a command such as `:sit`. `Chat.write` leaves the
words in the chat box without sending them.

## Roll a dice

```rust
#[plugin]
struct Dice;

#[actions]
impl Dice {
    /// Rolls a dice, of 6 sides if you do not say how many.
    #[command("roll")]
    fn roll(&mut self, sides: Option<i32>) {
        let sides = sides.unwrap_or(6).max(1);
        Chat.say(format!("{} of {sides}", Random.number(1..=sides)));
    }
}
```

## Know when a friend comes

```rust
#[plugin]
struct Doorbell {
    only_hearts: bool,
}

#[events]
impl Events for Doorbell {
    fn friend_online(&mut self, friend: &Friend) {
        if self.only_hearts && friend.relationship != Some(Relationship::Heart) {
            return;
        }
        Notifications.show_with(format!("{} is here", friend.name), NotificationPicture::Face(friend.look.clone()));
        Sound::MessageReceived.play();
    }
}

#[actions]
impl Doorbell {
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.toggle("Only those with a heart", &mut self.only_hearts);
    }
}
```

This one is for the hotel. For those who enter the room, use `user_entered`.

## Hide everybody

```rust
#[plugin]
struct Alone {
    #[skip]
    is_on: bool,
}

#[actions]
impl Alone {
    /// Hides the others, or shows them again.
    #[key(Key::F8)]
    #[command("alone")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
        for things in [Things::Users, Things::Bots, Things::Pets] {
            if self.is_on { things.hide() } else { things.clean() }
        }
    }
}
```

Those who enter later are hidden too. After it, `Things::Friends.show()` leaves only your friends.

`#[skip]` is there because the plugin starts with everybody in sight. To have it on the next time too, see
[the room](room.md#changing-how-you-see-it).

## Hide those dressed the same

For a room full of copies of the same avatar:

```rust
#[plugin]
struct Copies;

#[actions]
impl Copies {
    /// Hides everybody who is dressed like this one.
    #[menu(Menu::User, "Hide those dressed the same")]
    fn hide(&mut self, user: User) {
        Things::Wearing(user.look).hide();
    }

    /// Shows everybody again.
    #[command("unhide")]
    fn show_all(&mut self) {
        Scenery.clean_all();
    }
}
```

`Things::PointsUpTo(100).hide()` hides those with few achievement points.

## Add something to the menu of a user

```rust
#[plugin]
struct Extras;

#[actions]
impl Extras {
    #[menu(Menu::User, "Copy the name")]
    #[menu(Menu::Bot, "Copy the name")]
    #[menu(Menu::Pet, "Copy the name")]
    fn copy_name(&mut self, name: String) {
        Clipboard.write(&name);
    }

    #[menu(Menu::User, "Open the profile", if !user.is_staff)]
    fn profile(&mut self, user: User) {
        user.open_profile();
    }

    #[menu(Menu::Furni, "Copy the code")]
    fn copy_code(&mut self, furni: Furni) {
        Clipboard.write(&furni.class.code);
    }
}
```

## See who has come

A window with a list and a field to look in it:

```rust
#[plugin]
struct Visitors {
    names: Vec<String>,
    #[skip]
    search: String,
}

#[events]
impl Events for Visitors {
    fn user_entered(&mut self, user: &User) {
        if !self.names.contains(&user.name) {
            self.names.push(user.name.clone());
        }
    }
}

#[actions]
impl Visitors {
    /// Opens the list of those who have come.
    #[window("Visitors", width = 260)]
    #[toolbar("icon.png", "Visitors", count = self.names.len())]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(format!("{} visitors", self.names.len())).bold();
        ui.input("", &mut self.search).placeholder("Look for somebody");
        let words = self.search.to_lowercase();
        ui.list(180, |ui| {
            for name in self.names.iter().filter(|name| name.to_lowercase().contains(&words)) {
                ui.text(name);
            }
        });
        if ui.button("Forget them").confirm("Do you want to forget everybody?").clicked() {
            self.names.clear();
        }
    }
}
```

## Change the light and the background

```rust
#[plugin]
struct Mood {
    is_on: bool,
    #[default(Color::PURPLE)]
    light: Color,
    #[default(140)]
    brightness: u8,
    #[default(Color::BLACK)]
    background: Color,
}

#[events]
impl Events for Mood {
    fn settings_changed(&mut self) {
        Scenery.clean_all();
        if self.is_on {
            Scenery.light(self.light, self.brightness);
            Scenery.background(self.background);
        }
    }
}

#[actions]
impl Mood {
    /// Changes the light and the background of the room.
    #[window("Mood", width = 280)]
    #[command("mood")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Another mood", &mut self.is_on);
        ui.color("Light", &mut self.light);
        ui.slider("Brightness", &mut self.brightness, 0..=255);
        ui.color("Background", &mut self.background);
    }
}
```

## Show numbers over the furni

```rust
#[plugin]
struct Labels {
    is_on: bool,
}

#[actions]
impl Labels {
    /// Shows the state of each furni, or hides it.
    #[command("states")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }

    #[overlay(if self.is_on)]
    fn states(&mut self, over: &mut Overlay) {
        for furni in Furniture.all() {
            over.furni(&furni).text(furni.state).background(Color::BLACK);
        }
    }
}
```

Put `furni.id` for its number, or `&furni.class.name` for its name.

## Use furni with one click

Hold Ctrl and click:

```rust
#[plugin]
struct Quick;

#[events]
impl Events for Quick {
    fn click(&mut self, click: &mut Click) {
        if !click.held.ctrl {
            return;
        }
        if let Some(furni) = click.target.furni() {
            furni.use_it();
            click.cancel();
        }
    }
}
```

## Click what is behind

For when a furni is in the way:

```rust
#[plugin]
struct Glass;

#[actions]
impl Glass {
    /// Makes a furni like glass: the clicks go through it.
    #[menu(Menu::Furni, "Like glass")]
    #[command("glass")]
    fn glass(&mut self, furni: Furni) {
        furni.paint(&Paint::new().opacity(40).click_through());
    }

    /// Everything as it was.
    #[command("solid")]
    fn solid(&mut self) {
        Scenery.clean_all();
    }
}
```

## Try a furni before having it

`:preview throne` shows one in front of you. Only you see it.

```rust
#[plugin]
struct Showroom;

#[actions]
impl Showroom {
    /// Shows a furni of the hotel in front of you.
    #[command("preview")]
    fn preview(&mut self, class: FurniClass) {
        if let Some(tile) = Me.tile() {
            class.show_ghost(Direction::East.from(tile), Direction::East, 0);
        }
    }

    /// Takes away the ones you looked at.
    #[command("unpreview")]
    fn remove(&mut self) {
        Scenery.remove_ghosts();
    }
}
```

## Count the furni

```rust
use std::collections::BTreeMap;

#[plugin]
struct Census;

#[actions]
impl Census {
    /// Counts the furni of the room.
    #[window("Census", width = 300)]
    #[command("census")]
    fn panel(&mut self, ui: &mut Ui) {
        let mut counts = BTreeMap::new();
        for furni in Furniture.all() {
            *counts.entry(furni.class.name).or_insert(0) += 1;
        }
        ui.list(260, |ui| {
            for (name, count) in counts {
                ui.text(format!("{count} x {name}"));
            }
        });
    }
}
```

## Remember the rooms I visit

```rust
#[plugin]
struct Footprints {
    rooms: Vec<(i32, String)>,
}

#[events]
impl Events for Footprints {
    fn room_entered(&mut self, entered: &RoomEntered) {
        if entered.was_here {
            return;
        }
        let room = &entered.room;
        self.rooms.retain(|(id, _)| *id != room.id);
        self.rooms.insert(0, (room.id, room.name.clone()));
        self.rooms.truncate(50);
    }
}

#[actions]
impl Footprints {
    /// Opens the rooms you have visited, the last one first.
    #[window("Footprints", width = 280)]
    #[command("footprints")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.list(240, |ui| {
            for (id, name) in &self.rooms {
                if ui.id(id, |ui| ui.link(name).clicked()) {
                    Room.go(*id);
                }
            }
        });
    }
}
```

`entered.was_here` says that you were already in the room when the plugin started, so it is not a new visit.

## Remember something about somebody

`:note Pip` and the menu of a user ask what to write. `:note Pip sells thrones` writes it at once.

```rust
use std::collections::BTreeMap;

#[plugin]
struct Notes {
    notes: BTreeMap<i32, String>,
}

#[actions]
impl Notes {
    /// Writes a note about somebody.
    #[menu(Menu::User, "Write a note")]
    #[command("note")]
    #[ask("What do you want to remember?")]
    fn write(&mut self, user: User, text: String) {
        self.notes.insert(user.id, text);
    }

    #[panel(Panel::User, "Note", if self.notes.contains_key(&user.id))]
    fn card(&mut self, ui: &mut Ui, user: User) {
        if let Some(note) = self.notes.get(&user.id) {
            ui.text(note);
        }
    }
}
```

## Look for a furni I have

`Inventory.kinds()` has each kind of furni with how many you have. A row that is asked `.clicked()` is clicked whole.

```rust
#[plugin]
struct Drawer {
    #[skip]
    search: String,
}

#[actions]
impl Drawer {
    /// Opens the list of your furni.
    #[window("Drawer", width = 320)]
    #[command("drawer")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.input("", &mut self.search).placeholder("Look for a furni");
        let words = self.search.to_lowercase();
        ui.list(260, |ui| {
            for kind in Inventory.kinds() {
                if !kind.class.name.to_lowercase().contains(&words) {
                    continue;
                }
                ui.id(&kind.class.code, |ui| {
                    let row = ui.row(|ui| {
                        ui.furni_icon(&kind.class.code);
                        ui.text(&kind.class.name);
                        ui.text(format!("x{}", kind.count));
                    });
                    if row.tip("See it in the room").clicked()
                        && let Some(tile) = Me.tile()
                    {
                        Scenery.remove_ghosts();
                        kind.class.show_ghost(Direction::East.from(tile), Direction::East, 0);
                    }
                });
            }
        });
    }
}
```

## Close my room with a key

The settings of the room are asked for and arrive at an event. What you do not change stays as it was.

```rust
#[plugin]
struct Doorkeeper {
    #[skip]
    is_asked: bool,
}

#[events]
impl Events for Doorkeeper {
    fn room_settings(&mut self, settings: &RoomSettings) {
        if self.is_asked {
            self.is_asked = false;
            let mut settings = settings.clone();
            settings.door = if settings.door == Door::Open { Door::Doorbell } else { Door::Open };
            settings.save();
        }
    }
}

#[actions]
impl Doorkeeper {
    /// Closes my room, or opens it again.
    #[key(Key::F8)]
    #[command("door")]
    fn turn(&mut self) {
        self.is_asked = true;
        MyRoom.ask_settings();
    }
}

#[test]
fn an_open_room_is_closed() {
    use plugins::testing::Client;

    let mut client = Client::with(Doorkeeper::default());
    client.press(Key::F8);
    assert!(client.did(|| MyRoom.ask_settings()));
}
```

`MyRoom.ask_rights()` and `MyRoom.ask_bans()` tell who has rights and who is banned, and each of them has
`user.take_rights()` or `user.unban()`.

## Another light at night

The dimmer keeps three lights. This one chooses the third when it gets dark.

```rust
#[plugin]
struct Dusk {
    #[skip]
    is_dark: bool,
}

#[events]
impl Events for Dusk {
    fn moods(&mut self, moods: &Moods) {
        let place = if self.is_dark { 3 } else { 1 };
        if let Some(mood) = moods.all.iter().find(|mood| mood.place == place) {
            mood.apply();
        }
    }
}

#[actions]
impl Dusk {
    #[every(Duration::from_secs(60))]
    fn look_at_the_clock(&mut self) {
        let is_dark = !(8..20).contains(&Clock.now().hour);
        if is_dark != self.is_dark && MoodLight.is_on() == Some(true) {
            self.is_dark = is_dark;
            MoodLight.ask();
        }
    }
}
```

A `Mood` is yours to change: `mood.color = Color::RED;` and then `mood.apply()`.

## Give an order to all my pets

```rust
#[plugin]
struct Trainer {
    #[default(PetOrder::Sit)]
    order: PetOrder,
}

#[actions]
impl Trainer {
    /// Tells my pets to do what I chose.
    #[command("pets")]
    fn call(&mut self) {
        let me = Me.about().map(|me| me.name).unwrap_or_default();
        for pet in Room.pets() {
            if pet.owner == me {
                pet.order(self.order);
            }
        }
    }

    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.choice("Order", &mut self.order);
    }
}
```

`pet.ask_care()` tells how it is at the event `pet_care`, and `pet.ask_orders()` which orders it knows at `pet_orders`.

## A timer in a corner

`:timer 5` counts five minutes down. The window has a pause.

```rust
#[plugin]
struct Kitchen {
    #[skip]
    timer: Timer,
}

#[actions]
impl Kitchen {
    /// Counts down some minutes.
    #[command("timer")]
    fn start(&mut self, minutes: u64) {
        self.timer.after(Duration::from_mins(minutes), |_: &mut Self| {
            Sound::CuckooClock.play();
            Notifications.show("Time is over");
        });
        Self::PANEL.open();
    }

    #[window("Timer", width = 240)]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(&self.timer).bold().centred();
        ui.progress("", self.timer.progress());
        ui.row(|ui| {
            if self.timer.is_running() {
                if ui.button("Pause").clicked() {
                    self.timer.pause();
                }
            } else if ui.button("Go on").clicked() {
                self.timer.go_on();
            }
            if ui.button("Stop").clicked() {
                self.timer.stop();
            }
        });
    }

    #[overlay(if !self.timer.is_stopped())]
    fn clock(&mut self, over: &mut Overlay) {
        over.corner(Corner::TopLeft).text(&self.timer).background(Color::BLACK);
    }
}
```

## Change the colour of the windows

```rust
#[plugin]
struct Painter {
    color: Option<Color>,
}

#[events]
impl Events for Painter {
    fn settings_changed(&mut self) {
        Theme.window_color(self.color);
        Theme.header_color(self.color);
        Theme.bar_color(self.color);
    }
}

#[actions]
impl Painter {
    /// Paints the windows, their headers and the bottom bar: `:paint pink`. Without a colour, as always.
    #[command("paint")]
    fn paint(&mut self, color: Option<Color>) {
        self.color = color;
    }
}
```

## Change the hotel view

```rust
#[plugin]
struct Snow;

#[events]
impl Events for Snow {
    fn started(&mut self, _: &Started) {
        Hotel.set_external_variable("landing.view.background_right.uri", "${image.library.url}reception/xmas15_background_hotel_right.png");
        for number in 1..=20 {
            let flake = format!("xmas2012/snowflake_size_1;randomwalk;{};-20;0;20;20;10;750", number * 150);
            Hotel.set_external_variable(format!("landing.view.bgobject.{number}"), flake);
        }
    }
}
```

`Hotel.set_external_variable` changes any of the `external_variables` of the hotel, and needs the permission of the same name.
The hotel view changes at once, and a window when it is opened again. What the client only reads when it starts does not change.
The addresses have to be of a host the hotel uses or of one your permission `web` names. `Hotel.reset_external_variable` gives
one back, and all of them go back when the plugin stops.

## Fewer notifications

```rust
#[plugin]
struct Calm;

#[events]
impl Events for Calm {
    fn notification(&mut self, notification: &mut Notification) {
        if matches!(notification.kind, NotificationKind::FriendOnline | NotificationKind::Achievement) {
            notification.cancel();
        }
    }
}
```

## Leave crowded rooms out of the navigator

```rust
#[plugin]
struct Peaceful {
    #[default(20)]
    most: i32,
}

#[events]
impl Events for Peaceful {
    fn navigator_results(&mut self, results: &mut NavigatorResults) {
        results.keep(|room| room.users <= self.most && room.door == Door::Open);
    }
}

#[actions]
impl Peaceful {
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.slider("The most people", &mut self.most, 0..=100);
    }
}
```

## No trades

```rust
#[plugin]
struct NoTrades;

#[events]
impl Events for NoTrades {
    fn trade_opened(&mut self, opened: &mut TradeOpened) {
        opened.cancel();
        Chat.notice(format!("{} wanted to trade", opened.name));
    }
}
```

## No polls

```rust
#[plugin]
struct NoPolls;

#[events]
impl Events for NoPolls {
    fn poll_offered(&mut self, poll: &mut PollOffer) {
        poll.cancel();
    }
}
```

The questions somebody asks the whole room are other events: `quiz_asked`, `quiz_voted` and `quiz_finished`.

## Spare the computer

```rust
#[plugin]
struct Thrifty {
    #[skip]
    is_on: bool,
}

#[actions]
impl Thrifty {
    /// Draws fewer pictures per second, or as many as before.
    #[key(Key::F9)]
    fn turn(&mut self) {
        self.is_on = !self.is_on;
        Camera.limit_fps(self.is_on.then_some(15));
    }
}
```

## Know what a furni costs

```rust
#[plugin]
struct Appraiser;

#[events]
impl Events for Appraiser {
    fn market_prices(&mut self, prices: &MarketPrices) {
        Chat.notice(format!("{}: from {} credits, usually {}", prices.name, prices.lowest, prices.average));
    }
}

#[actions]
impl Appraiser {
    /// Says what a furni costs in the marketplace.
    #[menu(Menu::Furni, "What does it cost?")]
    #[command("cost")]
    fn ask(&mut self, class: FurniClass) {
        Market.ask_prices(&class.code);
    }
}
```

The answer takes a moment: [Asking and waiting](asking.md).

## Read a page of the web

Say in your `Cargo.toml` which page it reads, why, and what it does there ([the web](web.md#reading-a-page)):

```toml
[package.metadata.plugin.permissions.web]
hosts = ["example.com"]
en = "To tell you the weather"
does = { en = "Reads the weather of the day from example.com" }
```

```rust
#[plugin]
struct Weather;

#[events]
impl Events for Weather {
    fn web_page(&mut self, page: &WebPage) {
        let words = page.text().unwrap_or_else(|| "The page does not answer".to_owned());
        Notifications.show(&words);
    }
}

#[actions]
impl Weather {
    /// Says what the weather is like.
    #[command("weather")]
    fn ask(&mut self) {
        Web.ask("https://example.com/weather.txt");
    }
}
```

## Speak the language of the player

Write the plugin in English:

```rust
#[plugin]
struct Counter {
    clicks: u32,
}

#[actions]
impl Counter {
    /// Counts your clicks.
    #[window("Counter", width = 240)]
    #[command("counter")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(format!("{} clicks so far", self.clicks));
        if ui.button("One more").clicked() {
            self.clicks += 1;
        }
    }
}
```

And the Spanish in `texts/es.json`. `{}` is whatever changes:

```json
{
  "Counter": "Contador",
  "{} clicks so far": "{} clics hasta ahora",
  "One more": "Uno más"
}
```

[Languages](assets.md#languages) has the rest.

## Undo in the editor of the floor

`floor_plan` comes once for each stroke, and `FloorEditor.set_plan` changes what is drawn. Nothing reaches the room until it is
saved.

```rust
#[plugin]
struct Undo {
    #[skip]
    now: FloorPlan,
    #[skip]
    before: Vec<FloorPlan>,
    #[skip]
    after: Vec<FloorPlan>,
}

#[events]
impl Events for Undo {
    fn floor_plan(&mut self, change: &FloorPlanChange) {
        match change.why {
            FloorChange::Loaded => self.before.clear(),
            FloorChange::Drawn => self.before.push(self.now.clone()),
            _ => return,
        }
        self.after.clear();
        self.now = change.plan.clone();
    }
}

#[actions]
impl Undo {
    /// Takes back the last stroke.
    #[key(Modifier::Ctrl, Key::Z)]
    fn undo(&mut self) {
        if let Some(plan) = self.before.pop() {
            self.after.push(std::mem::replace(&mut self.now, plan));
            FloorEditor.set_plan(&self.now);
        }
    }

    /// Draws again what was taken back.
    #[key(Modifier::Ctrl, Key::Y)]
    fn redo(&mut self) {
        if let Some(plan) = self.after.pop() {
            self.before.push(std::mem::replace(&mut self.now, plan));
            FloorEditor.set_plan(&self.now);
        }
    }
}

#[test]
fn a_stroke_is_taken_back() {
    use plugins::testing::Client;

    let mut client = Client::with(Undo::default());
    client.draw_floor(|plan| plan.set_height((3, 4), 2));
    client.press_with(Modifier::Ctrl, Key::Z);
    assert_eq!(client.plugin().now.height((3, 4)), Some(0));
}
```

## Draw the floor in a window of yours

It shows the plan of the editor from above, and raises the tiles where you drag. `FloorEditor.taken` says which ones have furni:
they are grey, because the editor does not let anybody change them.

```rust
const SIDE: i32 = 8;

#[plugin]
struct FromAbove {
    #[skip]
    is_raised: Vec<Tile>,
}

#[actions]
impl FromAbove {
    /// Opens the plan of the floor seen from above.
    #[window("The floor from above", width = 544)]
    #[command("above")]
    fn window(&mut self, ui: &mut Ui) {
        let Some(mut plan) = FloorEditor.plan() else {
            if ui.button("Open the editor of the floor").clicked() {
                Page::FloorEditor.open();
            }
            return;
        };
        let taken = FloorEditor.taken();
        let touch = ui
            .canvas(512, 512, |draw| {
                for (y, row) in (0..).zip(&plan.rows) {
                    let taken: Vec<i32> = taken.iter().filter(|tile| tile.y == y).map(|tile| tile.x).collect();
                    draw.layer((row, &taken), |draw| {
                        for (x, height) in (0..).zip(row) {
                            let Some(height) = height else { continue };
                            let color = if taken.contains(&x) { Color::GREY } else { Color::rgb(60 + height * 6, 130, 200) };
                            draw.rect((x * SIDE, y * SIDE), (7, 7)).color(color);
                        }
                    });
                }
            })
            .touched();
        let Some(touch) = touch else { return };
        if touch.gesture == Gesture::Pressed {
            self.is_raised.clear();
        }
        for point in touch.trail() {
            let tile = Tile { x: point.x.div_euclid(SIDE), y: point.y.div_euclid(SIDE) };
            if let Some(height) = plan.height(tile).filter(|_| !self.is_raised.contains(&tile)) {
                self.is_raised.push(tile);
                plan.set_height(tile, height + 1);
            }
        }
        FloorEditor.set_plan(&plan);
    }
}
```

## A window like the one of the client

The same plan, with the buttons, the tiles, the colours and the frame of the editor of the client, and a zoom of its own. It grows
with its window. The button saves the floor, as the one of the editor does: `FloorEditor.save` only works right after a click in your
window, and needs the permission `floor`:

```html views/plan.html
<div class="plan" params="relative_horizontal_scale_strech relative_vertical_scale_strech">
  <ui-container-button id="raise" class="skin-3 tool"><img src="floor_plan_editor_raise_tile" class="skin-3 icon"/></ui-container-button>
  <ui-container-button id="lower" class="skin-3 tool"><img src="floor_plan_editor_sink_tile" class="skin-3 icon"/></ui-container-button>
  <button id="closer" class="skin-3 button-shiny-regular">+</button>
  <button id="farther" class="skin-3 button-shiny-regular">-</button>
  <button id="save" class="skin-3 button-shiny-regular">Save</button>
  <canvas id="floor" params="relative_horizontal_scale_strech relative_vertical_scale_strech"/>
</div>

<style>
.plan { position: relative; width: 460px; height: 320px; }
.tool { position: absolute; top: 0px; width: 51px; height: 42px; }
.icon { position: absolute; left: 5px; top: 1px; width: 40px; height: 40px; }
#raise { left: 0px; }
#lower { left: 55px; }
#closer { position: absolute; left: 0px; top: 48px; width: 51px; height: 26px; }
#farther { position: absolute; left: 55px; top: 48px; width: 51px; height: 26px; }
#save { position: absolute; left: 0px; top: 80px; width: 106px; height: 26px; }
#floor { position: absolute; left: 116px; top: 0px; width: 344px; height: 320px; }
</style>
```

```rust
#[view("plan.html")]
struct Plan;

#[plugin]
struct Heights {
    #[skip]
    is_lowering: bool,
    #[skip]
    sight: Sight,
}

fn place(x: i32, y: i32) -> Point {
    Point { x: (x - y) * 8 + 164, y: (x + y) * 4 }
}

#[actions]
impl Heights {
    /// Opens the plan with a zoom.
    #[window("Heights", width = 506, height = 380, resizable = true)]
    #[command("heights")]
    fn window(&mut self, ui: &mut Ui) {
        ui.frame(Color::of(0xFF8D00));
        let mut plan = FloorEditor.plan().unwrap_or_default();
        let taken = FloorEditor.taken();
        ui.view(|view: &mut Plan| {
            if view.raise.clicked() || view.lower.clicked() {
                self.is_lowering = view.lower.clicked();
            }
            view.raise.active(!self.is_lowering);
            view.lower.active(self.is_lowering);
            if view.closer.clicked() {
                self.sight.zoom_to(self.sight.zoom + 1);
            }
            if view.farther.clicked() {
                self.sight.zoom_to(self.sight.zoom - 1);
            }
            view.save.enable(FloorEditor.can_save());
            if view.save.clicked() {
                FloorEditor.save();
            }
            let touch = view
                .floor
                .draw(|draw| {
                    for tile in plan.tiles() {
                        let height = plan.height(tile).unwrap_or(0);
                        let is_taken = taken.contains(&tile);
                        let color = if is_taken { FloorPlan::color_when_taken(height) } else { FloorPlan::color(height) };
                        draw.client_image("floor_editor_tile_base_png", place(tile.x, tile.y)).color(color);
                    }
                })
                .zoom(4)
                .movable()
                .sight(&mut self.sight)
                .touched();
            let Some(touch) = touch.filter(|touch| touch.gesture == Gesture::Clicked) else { return };
            let (across, down) = (touch.at.x - 172, touch.at.y);
            let tile = Tile { x: (down * 2 + across).div_euclid(16), y: (down * 2 - across).div_euclid(16) };
            if let Some(height) = plan.height(tile) {
                plan.set_height(tile, if self.is_lowering { height.saturating_sub(1) } else { height + 1 });
                FloorEditor.set_plan(&plan);
            }
        });
    }
}

#[test]
fn a_tile_is_raised_and_lowered_and_the_zoom_moves() {
    use plugins::testing::Client;

    let mut client = Client::with(Heights::default());
    client.open_page(Page::FloorEditor);
    let middle = (172 + (2 - 1) * 8, (2 + 1) * 4 + 4);
    client.open(Heights::WINDOW).on_canvas("floor").click_canvas(middle).click_canvas(middle);
    client.open(Heights::WINDOW).click("lower").on_canvas("floor").click_canvas(middle);
    client.draw_floor(|plan| assert_eq!(plan.height((2, 1)), Some(1)));
    client.open(Heights::WINDOW).click("save");
    assert!(client.did(|| FloorEditor.save()));
    let seen = Sight { width: 344, height: 320, ..Sight::default() };
    client.open(Heights::WINDOW).see_canvas(seen).click("closer");
    assert_eq!((client.plugin().sight.zoom, client.plugin().sight.corner), (2, (86, 80).into()));
}
```

## A bar with slots

`Panel::Bottom` is a strip over the chat box, without a title, that the player can move, fold and turn. The slots receive what the
player drags to them. In a window they look like those of the inventory, and `ui.grid` puts them together. This one remembers
three furni and places them, in a bar with its own colour:

```rust
#[plugin]
struct Favourites {
    kept: [String; 3],
}

#[actions]
impl Favourites {
    #[panel(Panel::Bottom, "Favourites")]
    fn bar(&mut self, ui: &mut Ui) {
        ui.frame(Color::PURPLE);
        for (number, class) in (1..).zip(&mut self.kept) {
            let slot = ui.slot(number).label(number);
            let slot = if class.is_empty() { slot } else { slot.furni(&*class).count(Inventory.count(&*class)) };
            match slot.touched() {
                Some(SlotTouch::Clicked) => Inventory.place_many(&*class),
                Some(SlotTouch::PulledOut) => Inventory.find(&*class).iter().for_each(OwnedFurni::place),
                Some(SlotTouch::ClickedRight) => class.clear(),
                Some(SlotTouch::Dropped(Carried::Furni(furni))) => *class = furni.code,
                _ => {}
            }
        }
    }
}
```

## A chart

It draws how many people there have been in the room in the last hour. The curve goes through every count, the marker slides to the
minute under the pointer, and what does not change is in a [layer](windows.md#when-it-has-many-things):

```rust
const MOST: usize = 60;
const BOTTOM: i32 = 130;
const ORANGE: Color = Color::of(0xE8871E);
const DARK: Color = Color::of(0x17303C);

#[plugin]
struct Visits {
    #[skip]
    counts: Vec<i32>,
    #[skip]
    shown: Option<usize>,
}

impl Visits {
    fn place(&self, minute: usize) -> Point {
        let most = self.counts.iter().copied().max().unwrap_or(0).max(1);
        Point { x: 10 + minute as i32 * 5, y: BOTTOM - self.counts[minute] * 90 / most }
    }
}

#[actions]
impl Visits {
    #[every(Duration::from_secs(60))]
    fn count(&mut self) {
        if self.counts.len() == MOST {
            self.counts.remove(0);
        }
        self.counts.push(Users.all().len() as i32);
    }

    /// Opens the chart of the visits.
    #[window("Visits", width = 348)]
    #[command("visits")]
    fn chart(&mut self, ui: &mut Ui) {
        let touch = ui
            .canvas(316, 140, |draw| {
                draw.layer(&self.counts, |draw| {
                    draw.rect((0, 0), (316, 140)).color(Color::WHITE).round(6);
                    let points = (0..self.counts.len()).map(|minute| self.place(minute));
                    draw.path(points).curved().width(3).color(ORANGE).fill_to(BOTTOM);
                });
                let Some(minute) = self.shown.filter(|minute| *minute < self.counts.len()) else { return };
                let at = self.place(minute);
                draw.circle(at, 6).color(Color::WHITE).smooth().id(1).glide();
                draw.circle(at, 4).color(ORANGE).smooth().id(1).glide();
                let left = (at.x - 40).clamp(4, 232);
                draw.rect((left, 6), (80, 22)).color(DARK).round(6).id(2).glide();
                let count = format!("{} people", self.counts[minute]);
                draw.text(count, (left + 40, 17)).centred().bold().color(Color::WHITE).id(2).glide();
            })
            .follow_pointer()
            .touched();
        if let Some(touch) = touch {
            self.shown = (touch.gesture != Gesture::Left).then(|| ((touch.at.x - 8) / 5).max(0) as usize);
        }
    }
}

#[test]
fn the_minute_under_the_pointer_says_its_count() {
    use plugins::testing::Client;

    let mut client = Client::with(Visits { counts: vec![1, 4, 2], ..Visits::default() });
    assert!(client.open(Visits::CHART).hover_canvas((15, 60)).shows("4 people"));
}
```
