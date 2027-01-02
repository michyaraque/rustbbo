# Calls

This page is written from the code. Do not change it by hand.

Every call, by area. An area is a part of the client: write its name, a dot, and the editor lists the rest. A call with `->` answers at once. One without it is an order. `impl ToString` takes a text, a `format!(…)` or a number, and `impl Into<Tile>` a `Tile` or its two numbers: `(4, 7)`.

[Avatar](#avatar) · [Camera](#camera) · [Chat](#chat) · [Clipboard](#clipboard) · [Clock](#clock) · [Collectibles](#collectibles) · [Console](#console) · [Friends](#friends) · [Furniture](#furniture) · [Groups](#groups) · [Hotel](#hotel) · [Inventory](#inventory) · [Keyboard](#keyboard) · [Looks](#looks) · [Market](#market) · [Me](#me) · [MoodLight](#moodlight) · [MyRoom](#myroom) · [Navigator](#navigator) · [Notifications](#notifications) · [Packets](#packets) · [Pets](#pets) · [Pointer](#pointer) · [Progress](#progress) · [Purse](#purse) · [Random](#random) · [Room](#room) · [Scenery](#scenery) · [Shop](#shop) · [SnowWar](#snowwar) · [Sounds](#sounds) · [Storage](#storage) · [Theme](#theme) · [Trade](#trade) · [Users](#users) · [Web](#web) · [Windows](#windows) · [Wired](#wired) · [Client](#client) · [FloorEditor](#flooreditor) · [FriendBar](#friendbar) · [Ai](#ai) · [Plugins](#plugins)

## Avatar

The avatars of the room, by their place in it: `user.index`.

| Call | What it does | Permission |
|---|---|---|
| `Avatar.give_hand_item(index: i32)` | Gives what you have in your hand to a user or a pet. `user.give_hand_item()` does the same. | [interact](permissions.md#interact) |
| `Avatar.hand_items() -> Vec<HandItem>` | Everything that can be in a hand and has a name. `HandItem::all()` does the same. |  |
| `Avatar.effects() -> Vec<Effect>` | Every effect that has a name. `Effect::all()` does the same. |  |
| `Avatar.spot(index: i32) -> Option<Spot>` | Where a user, bot or pet is and where it looks. `user.spot()` does the same. |  |
| `Avatar.click(index: i32)` | Clicks a user, bot or pet. `user.click()` does the same. | [click](permissions.md#click) |
| `Avatar.way_to(index: i32, tile: impl Into<Tile>) -> Vec<Tile>` | The tiles a user, bot or pet would step on to get to one. `user.way_to(tile)` does the same. |  |
| `Avatar.walk_ahead(index: i32, way: &[Tile])` | Shows a user, bot or pet walking before the hotel says so. `user.walk_ahead(&way)` does the same. |  |

## Camera

The view of the room.

| Call | What it does | Permission |
|---|---|---|
| `Camera.zoom() -> Zoom` | How close the room is seen now. |  |
| `Camera.set_zoom(zoom: Zoom)` | Moves closer or away. |  |
| `Camera.set_zoom_percent(percent: u32)` | Moves to any size: 100 is the usual one, 150 is half more. The pixels are not all equal between two sizes of `Zoom`. |  |
| `Camera.move_by(right: i32, down: i32)` | Moves the room to the right and down this many pixels. With negative numbers, to the left and up. |  |
| `Camera.look_at(tile: impl Into<Tile>)` | Puts a tile in the middle of the screen. |  |
| `Camera.reset()` | Puts it back as when you entered the room. |  |
| `Camera.follow(index: i32)` | Goes with a user, bot or pet of the room. `user.follow()` does the same. |  |
| `Camera.stop_following()` | Stops going with somebody. |  |
| `Camera.mirror()` | Turns the room as in a mirror, or back. When the plugin stops it is as it was. |  |
| `Camera.is_mirrored() -> bool` | Whether the room is seen as in a mirror. |  |
| `Camera.limit_fps(fps: Option<u32>)` | Draws at most this many pictures per second while the plugin runs, to spare the computer: `Some(30)`. With nothing, as many as before. It never draws more than the player chose. |  |
| `Camera.play(show: RoomShow)` | Moves or lights the whole room for a moment. `RoomShow::Shake.play()` does the same. |  |

## Chat

The chat of the room.

| Call | What it does | Permission |
|---|---|---|
| `Chat.say(text: impl ToString)` | Says it to the room with the bubble you have chosen. | [speak](permissions.md#speak) |
| `Chat.shout(text: impl ToString)` | Shouts it to the room with the bubble you have chosen. | [speak](permissions.md#speak) |
| `Chat.whisper(name: impl ToString, text: impl ToString)` | Whispers it to a user with the bubble you have chosen. | [speak](permissions.md#speak) |
| `Chat.say_with(voice: Voice, text: impl ToString, bubble: Bubble)` | Says or shouts it with another bubble. `Bubble::Hearts.say("hi")` does the same. | [speak](permissions.md#speak) |
| `Chat.whisper_with(name: impl ToString, text: impl ToString, bubble: Bubble)` | Whispers it with another bubble. `Bubble::Hearts.whisper("Pip", "hi")` does the same. | [speak](permissions.md#speak) |
| `Chat.notice(text: impl ToString)` | Shows a line only you can see. |  |
| `Chat.notice_with(text: impl ToString, bubble: Bubble)` | Shows a line only you can see with any bubble. `Bubble::NoticeRed.notice("careful")` does the same. |  |
| `Chat.bubble() -> Bubble` | The bubble you speak with. |  |
| `Chat.my_bubbles() -> Vec<Bubble>` | Every bubble you can speak with. |  |
| `Chat.choose_bubble(bubble: Bubble)` | Chooses the bubble you speak with while the plugin runs, when it is one of yours. The one the player chooses later wins. | [speak](permissions.md#speak) |
| `Chat.written() -> String` | What is written in the chat box and not sent yet. | [speak](permissions.md#speak) |
| `Chat.write(text: impl ToString)` | Puts another text in the chat box, without sending it. An empty one clears it. | [speak](permissions.md#speak) |
| `Chat.color_written(color: Option<Color>)` | Colours what you write in the chat box, or gives its colour back with `None`. |  |
| `Chat.resize(percent: u32)` | Changes the size of the letters of the bubbles, in percent. 100 gives back the one you had. |  |
| `Chat.hide_bubbles_of(speaker: Speaker)` | Hides the bubbles of everybody of a kind. They stay in the history. |  |
| `Chat.show_bubbles_of(speaker: Speaker)` | Shows again the bubbles of everybody of a kind. |  |
| `Chat.hide_bubbles_of_user(name: impl ToString)` | Hides the bubbles of the one with this name. They stay in the history. |  |
| `Chat.show_bubbles_of_user(name: impl ToString)` | Shows again the bubbles of the one with this name. |  |
| `Chat.blocked_seconds() -> Option<u32>` | The seconds until you can speak again, when you wrote too fast. |  |
| `Chat.history() -> Vec<PastLine>` | Every line of the history, the oldest first. | [chat](permissions.md#chat) |
| `Chat.clear_screen()` | Takes the bubbles away from the screen. |  |
| `Chat.clear_history()` | Empties the history. |  |
| `Chat.commands() -> Vec<CommandInfo>` | Every command that can be written, those of the client and those of the plugins. |  |
| `Chat.run(line: impl ToString)` | Runs a command or says a line as if you had written it: `Chat.run(":sit")`.  A command that does what needs another permission, such as `:kick` or the one of another plugin, is left in the chat box for the player to send it, unless this plugin has that permission too. | [speak](permissions.md#speak) |
| `Chat.color_box(color: Option<Color>)` | Paints the whole chat box with a colour: `Chat.color_box(Some(Color::GREEN))`. `None` gives back its own. |  |

## Clipboard

The clipboard of the computer.

| Call | What it does | Permission |
|---|---|---|
| `Clipboard.write(text: impl ToString)` | Copies a text. | [clipboard](permissions.md#clipboard) |
| `Clipboard.read() -> Option<String>` | The copied text. Only right after the user clicks something in a window of the plugin: any other time there is nothing. | [read_clipboard](permissions.md#read_clipboard) |

## Clock

The time.

| Call | What it does | Permission |
|---|---|---|
| `Clock.today() -> Day` | The day of the computer: `if self.day != Clock.today() { … }`. |  |
| `Clock.after(wait: Duration, run: impl FnOnce(&mut P))` | Runs something once, after some time. A `Timer` does it too, and can be stopped. `Clock.after(Duration::from_secs(5), Self::ring);` or, for more than one thing, `\|plugin\| { … }` in its place. |  |
| `Clock.now() -> Date` | The date and the time of the computer. |  |
| `Clock.seconds() -> i64` | Seconds since 1970, to compare two moments or save one. |  |
| `Clock.open_for() -> Duration` | How long the client has been open. |  |
| `Clock.wake(number: u32, wait: Duration, again: Again)` | Wakes the plugin later. `Clock.after(…)` and a `Timer` are easier. |  |
| `Clock.forget(number: u32)` | Forgets a wake. `timer.stop()` is easier. |  |
| `Clock.automate(number: u32, period: Duration)` | Wakes the plugin again and again, to do things in the name of the player. `timer.automate(…)` is easier. | [automation](permissions.md#automation) |

## Collectibles

Your collectibles.

| Call | What it does | Permission |
|---|---|---|
| `Collectibles.ask()` | Asks the hotel for your collections. They arrive later at the event `collections`. | [inventory](permissions.md#inventory) |

## Console

What the author of the plugin reads while they try it.

| Call | What it does | Permission |
|---|---|---|
| `Console.log(text: impl ToString)` | Writes a line in the terminal and in the developer window. `log!("walked to {}", step.tile)` is easier. |  |

## Friends

Your friends.

| Call | What it does | Permission |
|---|---|---|
| `Friends.all() -> Vec<Friend>` | All of them, by name. | [friends](permissions.md#friends) |
| `Friends.online() -> Vec<Friend>` | Those who are in the hotel now, by name. | [friends](permissions.md#friends) |
| `Friends.named(name: impl ToString) -> Option<Friend>` | The one with this name, in capitals or not. | [friends](permissions.md#friends) |
| `Friends.with_id(id: i32) -> Option<Friend>` | The one with this account number. | [friends](permissions.md#friends) |
| `Friends.follow(id: i32)` | Goes to the room where a friend is. | [friends](permissions.md#friends) |
| `Friends.set_relationship(id: i32, relationship: Option<Relationship>)` | Says what a friend is to you, or forgets it with `None`. | [friends](permissions.md#friends) |
| `Friends.requests() -> Vec<FriendRequest>` | Those who asked to be your friends and wait for an answer. | [friends](permissions.md#friends) |
| `Friends.accept(id: i32)` | Accepts somebody who asked to be your friend. | [friends](permissions.md#friends) |
| `Friends.decline(id: i32)` | Says no to somebody who asked to be your friend. | [friends](permissions.md#friends) |
| `Friends.remove(id: i32)` | Takes a friend out of your list. | [friends](permissions.md#friends) |
| `Friends.open_chat(id: i32)` | Opens the conversation with a friend. |  |
| `Friends.send(id: i32, text: impl ToString)` | Sends a private message to a friend. | [messages](permissions.md#messages) |
| `Friends.invite(ids: &[i32], text: impl ToString)` | Invites some friends to the room where you are. | [messages](permissions.md#messages) |

## Furniture

The furni of the room.

| Call | What it does | Permission |
|---|---|---|
| `Furniture.all() -> Vec<Furni>` | Every furni of the room, on the floor and on the walls. |  |
| `Furniture.named(name: impl ToString) -> Vec<Furni>` | The furni of the room with this name or this code, in capitals or not. |  |
| `Furniture.near(tile: impl Into<Tile>, distance: i32) -> Vec<Furni>` | The furni of the floor at this distance of a tile or less. With 0, the ones on the tile. |  |
| `Furniture.selected() -> Option<Furni>` | The one that is selected. |  |
| `Furniture.under_pointer() -> Option<Furni>` | The one under the pointer. |  |
| `Furniture.with_id(id: FurniId) -> Option<Furni>` | One of them by its id. |  |
| `Furniture.of_class(code: impl ToString) -> Vec<Furni>` | The ones with this code. `class.in_room()` does the same. |  |
| `Furniture.class_named(name: impl ToString) -> Option<FurniClass>` | A kind of furni of the hotel by its name or its code. `FurniClass::named("…")` does the same. |  |
| `Furniture.search_classes(words: impl ToString) -> Vec<FurniClass>` | The kinds of furni whose name has these words, or whose code begins so, 100 at most. `FurniClass::search("…")` does the same. |  |
| `Furniture.photo(id: FurniId) -> Option<Photo>` | The photo that one of the wall shows. `furni.photo()` does the same. |  |
| `Furniture.use_it(id: FurniId)` | Uses one, like a double click. `furni.use_it()` does the same. | [furni](permissions.md#furni) |
| `Furniture.click(id: FurniId)` | Clicks one. `furni.click()` does the same. | [click](permissions.md#click) |
| `Furniture.move_to(id: FurniId, tile: impl Into<Tile>, direction: Direction)` | Moves one to a tile. `furni.move_to(tile)` does the same. | [furni](permissions.md#furni) |
| `Furniture.turn(id: FurniId)` | Turns one to its next direction. `furni.turn()` does the same. | [furni](permissions.md#furni) |
| `Furniture.pick_up(id: FurniId)` | Picks one up. `furni.pick_up()` does the same. | [furni](permissions.md#furni) |
| `Furniture.shape(code: impl ToString) -> Option<FurniShape>` | How high a kind of furni is and where it can look, by its code. `class.shape()` does the same. |  |
| `Furniture.carry_at(height: Option<f32>)` | Shows at this height the furni that goes with the pointer, to place it or to move it. `None` shows it on what there is again. It only changes how it is seen: the hotel still leaves it on what there is. |  |
| `Furniture.palette(id: FurniId) -> Vec<Color>` | The colours that one can be painted with. It is empty when it cannot change its colour. `furni.palette()` does the same. |  |
| `Furniture.color(id: FurniId) -> Option<Color>` | The colour that one is painted with. `furni.color()` does the same. |  |
| `Furniture.recolor(id: FurniId, color: Color)` | Paints one with a colour of its palette, when you have rights. `furni.recolor(color)` does the same. | [furni](permissions.md#furni) |
| `Furniture.states(code: impl ToString) -> Vec<i32>` | The states a kind of furni has pictures for, by its code. `class.states()` does the same. |  |
| `Furniture.carry_like(look: FurniLook)` | Turns and paints the furni that goes with the pointer, and the next ones like it: ask for it after `Inventory.place_many(…)` or another that takes one. It is placed so. The state only changes how it is seen until then: the hotel gives it its own. | [use_inventory](permissions.md#use_inventory) |
| `Furniture.fits(code: impl ToString, tile: impl Into<Tile>, direction: Direction) -> bool` | Whether a kind of furni can be left on a tile, looking there: all of it is on the floor of the room, at the same height, and nothing under it refuses to have things on it. `place.fits()` says it of what is about to be placed. |  |
| `Furniture.carry_anywhere()` | Shows what goes with the pointer also where it does not fit, until `carry_where_it_fits`. A click there tells `place_furni` and leaves nothing: it goes on with the pointer. |  |
| `Furniture.carry_where_it_fits()` | Shows what goes with the pointer only where it fits, as always. |  |
| `Furniture.set_stack_height(id: FurniId, height: f32)` | Gives a stacking or walking tile its height, from 0 to 80. What is left on it stays at that height. `furni.set_stack_height(1.5)` does the same. | [furni](permissions.md#furni) |
| `Furniture.carried_spot() -> Option<CarriedSpot>` | Where the furni that goes with the pointer would be left now, to place it or to move it. Nothing when there is none or it is not shown in the room. |  |
| `Furniture.spot(id: FurniId) -> Option<FurniSpot>` | Where one is, on the floor or on a wall. `furni.spot()` does the same. |  |
| `Furniture.recolor_alike(id: FurniId, alike: Alike, color: Color)` | Paints together all the furni of the room that are like one, when you have rights. Be careful: it also paints those that somebody placed for something else. `furni.recolor_alike(Alike::Color, color)` does the same. | [furni](permissions.md#furni) |
| `Furniture.classes(kind: FurniKind) -> Vec<FurniClass>` | Every class of a kind of furni, such as all the clothes or all the trophies of the hotel. |  |
| `Furniture.details(codes: &[String]) -> Vec<Option<FurniDetails>>` | What the hotel says of several classes, by their code and in the same order. `class.details()` does the same with one. Each call looks through every furni of the hotel, so for many it is much faster to ask for all of them at once. |  |

## Groups

The groups. The answers of the hotel arrive later as events.

| Call | What it does | Permission |
|---|---|---|
| `Groups.ask_mine()` | Asks the hotel for the groups you are in. They arrive at the event `my_groups`. | [groups](permissions.md#groups) |
| `Groups.ask(id: i32)` | Asks the hotel about a group without opening it. It arrives at the event `group`. |  |
| `Groups.ask_members(id: i32, page: u32)` | Asks the hotel for a page of the members of a group. The first page is 0. They arrive at the event `group_members`. |  |
| `Groups.find_members(id: i32, name: impl ToString)` | Asks the hotel for the members whose name has these letters. They arrive at the event `group_members`. |  |
| `Groups.join(id: i32)` | Enters a group, or asks to. | [groups](permissions.md#groups) |
| `Groups.leave(id: i32)` | Leaves a group. | [groups](permissions.md#groups) |
| `Groups.show_on_me(id: Option<i32>)` | Shows a group of yours on your avatar, or none. | [groups](permissions.md#groups) |
| `Groups.open(id: i32)` | Opens the window of a group. |  |
| `Groups.open_forum(id: i32)` | Opens the forum of a group. |  |

## Hotel

The hotel where the client is.

| Call | What it does | Permission |
|---|---|---|
| `Hotel.name() -> Option<HotelName>` | Which one it is, when it is one of the usual ones. |  |
| `Hotel.language() -> String` | The code of its language, like `en` or `es`. |  |
| `Hotel.online() -> Option<i32>` | How many people are connected, when the hotel has said it. |  |
| `Hotel.ping() -> Option<u32>` | How long the hotel takes to answer, in milliseconds, once it is known. |  |
| `Hotel.fps() -> u32` | How many pictures the client draws each second now. |  |
| `Hotel.version() -> String` | The version of this client. |  |
| `Hotel.translate(text: impl ToString) -> String` | A text of the plugin in the language of the player, from its folder `texts`. What a window, a notice or a notification shows is already translated: this is for a text made of others. |  |
| `Hotel.text(key: impl ToString) -> Option<String>` | A text of the hotel by its key, in its language: `Hotel.text("navigator.title")`. |  |
| `Hotel.external_variable(name: impl ToString) -> Option<String>` | The value of one of the `external_variables` of the hotel, by its name. |  |
| `Hotel.set_external_variable(name: impl ToString, value: impl ToString)` | Changes one of the `external_variables` while the plugin runs: `Hotel.set_external_variable("landing.view.bgobject.1", "")`.  The hotel view changes at once and a window when it is opened again. What the client only reads when it starts does not change. The addresses in the value have to be of a host the hotel uses or of one in the permission `web`. | [external_variables](permissions.md#external_variables) |
| `Hotel.reset_external_variable(name: impl ToString)` | Gives one of the `external_variables` the value it had before this plugin changed it. | [external_variables](permissions.md#external_variables) |

## Inventory

What you have. Each part is asked to the hotel the first time you want it: until it arrives the list is empty.

| Call | What it does | Permission |
|---|---|---|
| `Inventory.is_loaded(part: Belongings) -> bool` | Whether a part has already arrived. The event `inventory_loaded` says when. | [inventory](permissions.md#inventory) |
| `Inventory.furni() -> Vec<OwnedFurni>` | Your furni. | [inventory](permissions.md#inventory) |
| `Inventory.kinds() -> Vec<OwnedKind>` | Your furni by kinds, with how many you have of each one: `for kind in Inventory.kinds() { … }`. They go by their name. | [inventory](permissions.md#inventory) |
| `Inventory.find(name: impl ToString) -> Option<OwnedFurni>` | The first furni with this name or class. | [inventory](permissions.md#inventory) |
| `Inventory.count(name: impl ToString) -> u32` | How many furni you have with this name or class. | [inventory](permissions.md#inventory) |
| `Inventory.badges() -> Vec<OwnedBadge>` | Your badges. | [inventory](permissions.md#inventory) |
| `Inventory.bots() -> Vec<OwnedBot>` | Your bots. | [inventory](permissions.md#inventory) |
| `Inventory.pets() -> Vec<OwnedPet>` | Your pets. | [inventory](permissions.md#inventory) |
| `Inventory.place(furni: i32)` | Takes a furni with the pointer, to choose where it goes. `furni.place()` does the same. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_at(furni: i32, tile: impl Into<Tile>)` | Puts a furni on a tile of the room. `furni.place_at((4, 7))` does the same. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_bot(bot: i32, tile: impl Into<Tile>)` | Puts a bot on a tile of the room. `bot.place_at((4, 7))` does the same. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_pet(pet: i32, tile: impl Into<Tile>)` | Puts a pet on a tile of the room. `pet.place_at((4, 7))` does the same. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.wear_badges(codes: &[String])` | Wears these badges, by their code, and takes off the others. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.carried() -> Option<Carried>` | What goes with the pointer now, to be placed in the room. | [inventory](permissions.md#inventory) |
| `Inventory.place_many(name: impl ToString)` | Takes a furni with this name or class with the pointer. When it is placed the next one like it is taken, until there are no more or the player presses Escape. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.is_lent(name: impl ToString) -> bool` | Whether the Builders Club lends the furni with this name or class, and you can place it in this room. |  |
| `Inventory.search_lent(words: impl ToString) -> Vec<FurniClass>` | The furni of the Builders Club whose name has these words, or whose code begins so, 100 at most. `is_lent` says whether you can place one here. |  |
| `Inventory.place_lent(name: impl ToString)` | Takes a furni of the Builders Club with this name or class with the pointer, to choose where it goes. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_many_lent(name: impl ToString)` | The same as `place_lent`, but when it is placed another one is taken, until the player presses Escape. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.stop_placing()` | Leaves what goes with the pointer. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_looking(furni: i32, tile: impl Into<Tile>, direction: Direction)` | Puts a furni on a tile of the room, looking there. `furni.place_looking((4, 7), Direction::East)` does the same. | [use_inventory](permissions.md#use_inventory) |
| `Inventory.place_lent_at(name: impl ToString, tile: impl Into<Tile>, look: FurniLook)` | Puts a furni of the Builders Club with this name or class on a tile of the room. It looks to the `North` when the look does not say it, and the hotel gives it its own state. | [use_inventory](permissions.md#use_inventory) |

## Keyboard

The keyboard.

| Call | What it does | Permission |
|---|---|---|
| `Keyboard.is_held(key: Modifier) -> bool` | Whether Ctrl, Alt or Shift is held now. |  |
| `Keyboard.is_writing() -> bool` | Whether you are writing in the chat or in a field. No key reaches a plugin meanwhile. |  |

## Looks

The clothes and the wardrobe.

| Call | What it does | Permission |
|---|---|---|
| `Looks.garments(part: LookPart, gender: Gender) -> Vec<GarmentChoice>` | Everything that can be worn in a part of the look. |  |
| `Looks.colors(part: LookPart) -> Vec<GarmentColor>` | Every colour a part of the look can have. |  |
| `Looks.ask_wardrobe()` | Asks the hotel for the looks saved in your wardrobe. They arrive later at the event `wardrobe`. | [look](permissions.md#look) |
| `Looks.save(place: u32, look: &Look)` | Saves a look in a place of your wardrobe, from 1 to 10. | [look](permissions.md#look) |
| `Looks.open()` | Opens the window to change your look. |  |
| `Looks.ask_collectibles()` | Asks the hotel for your collectible looks, the ones that are worn whole. They arrive later at the event `collectible_looks`. | [look](permissions.md#look) |
| `Looks.wear_collectible(id: impl ToString)` | Wears one of your collectible looks, by its `id`. | [look](permissions.md#look) |
| `Looks.ask_featured()` | Asks the hotel for the looks that are worn the most now. They arrive later at the event `featured_looks`. |  |

## Market

The marketplace, where players sell to each other. A plugin can look but never buy nor sell.

| Call | What it does | Permission |
|---|---|---|
| `Market.ask(search: &MarketSearch)` | Looks for offers: `Market.ask(&MarketSearch::named("throne"))`. They arrive in the event `market_found`. | [shop](permissions.md#shop) |
| `Market.ask_prices(furni: impl ToString)` | Asks for the prices of a furni, by its class or its name. They arrive in the event `market_prices`. | [shop](permissions.md#shop) |
| `Market.ask_sales(state: SaleState)` | Asks for what you sell or have sold. It arrives in the event `market_sales`. | [shop](permissions.md#shop) |

## Me

Your avatar.

| Call | What it does | Permission |
|---|---|---|
| `Me.walk(tile: impl Into<Tile>)` | Walks to a tile of the room: `Me.walk((4, 7))`. | [walk](permissions.md#walk) |
| `Me.look_at(tile: impl Into<Tile>)` | Turns to look at a tile. `user.look_at()` looks at somebody. | [walk](permissions.md#walk) |
| `Me.tile() -> Option<Tile>` | Where you are, when you are in a room. |  |
| `Me.user() -> Option<User>` | Your avatar in the room. |  |
| `Me.about() -> Option<Myself>` | What the client knows about you, in a room or not. |  |
| `Me.wear(look: &Look)` | Changes your look: `Me.wear(&user.look)`. The hotel leaves out what you do not have. | [look](permissions.md#look) |
| `Me.change_motto(motto: impl ToString)` | Changes your motto. | [look](permissions.md#look) |
| `Me.dance(dance: Dance)` | Dances, or stops with `Dance::Stop`. | [look](permissions.md#look) |
| `Me.express(expression: Expression)` | Makes a gesture. `Expression::Wave.show()` does the same. | [look](permissions.md#look) |
| `Me.hold_sign(sign: Sign)` | Holds up a sign. `Sign::Heart.show()` does the same. | [look](permissions.md#look) |
| `Me.rest(posture: Posture)` | Sits down or stands up. | [look](permissions.md#look) |
| `Me.change_home_room(room: i32)` | Makes a room your home, by its number. | [look](permissions.md#look) |
| `Me.drop_hand_item()` | Drops what you hold in the hand. | [look](permissions.md#look) |
| `Me.effects() -> Vec<OwnEffect>` | Your effects. |  |
| `Me.use_effect(number: Option<u32>)` | Puts one of your effects on, by its number, or takes off the one you have with `None`. | [look](permissions.md#look) |

## MoodLight

The dimmer of the room where you are. It only answers when there is one and you may use it.

| Call | What it does | Permission |
|---|---|---|
| `MoodLight.is_on() -> Option<bool>` | Whether it is on. Nothing when the room has no dimmer. |  |
| `MoodLight.switch()` | Turns it on or off, as its button does. | [furni](permissions.md#furni) |
| `MoodLight.ask()` | Asks for the three lights it keeps. They arrive at the event `moods`. | [furni](permissions.md#furni) |
| `MoodLight.apply(mood: Mood)` | Lights the room with this and keeps it in its place. `mood.apply()` does the same. | [furni](permissions.md#furni) |

## MyRoom

The room where you are, when it is yours. In the rooms of others nothing happens.

| Call | What it does | Permission |
|---|---|---|
| `MyRoom.ask_settings()` | Asks the hotel for the settings of the room. They arrive at the event `room_settings`. | [room_settings](permissions.md#room_settings) |
| `MyRoom.save(settings: &RoomSettings)` | Saves the settings that arrived at `room_settings`, with what you changed. `settings.save()` does the same. | [room_settings](permissions.md#room_settings) |
| `MyRoom.ask_rights()` | Asks the hotel who has rights in the room. They arrive at the event `room_rights`. | [moderate](permissions.md#moderate) |
| `MyRoom.take_all_rights()` | Takes the rights away from everybody. | [moderate](permissions.md#moderate) |
| `MyRoom.ask_bans()` | Asks the hotel who is banned from the room. They arrive at the event `room_bans`. | [moderate](permissions.md#moderate) |
| `MyRoom.unban(id: i32)` | Lets somebody who is banned enter again. `user.unban()` does the same. | [moderate](permissions.md#moderate) |

## Navigator

The navigator, which finds rooms.

| Call | What it does | Permission |
|---|---|---|
| `Navigator.ask(look_in: LookIn, words: impl ToString)` | Looks for rooms without opening the navigator: `Navigator.ask(LookIn::Tag, "games")`. They arrive in the event `found_rooms`. | [navigator](permissions.md#navigator) |
| `Navigator.ask_list(list: RoomList)` | Asks for what a tab of the navigator has now. It arrives in the event `found_rooms`. | [navigator](permissions.md#navigator) |
| `Navigator.open(list: RoomList)` | Opens the navigator on one of its tabs. |  |
| `Navigator.open_search(look_in: LookIn, words: impl ToString)` | Opens the navigator with a search already written. |  |
| `Navigator.favourites() -> Vec<i32>` | The numbers of your favourite rooms, when the hotel has said them. | [navigator](permissions.md#navigator) |
| `Navigator.add_favourite(room: i32)` | Adds a room to your favourites. | [navigator](permissions.md#navigator) |
| `Navigator.remove_favourite(room: i32)` | Takes a room out of your favourites. | [navigator](permissions.md#navigator) |

## Notifications

The notifications of the corner and the alerts.

| Call | What it does | Permission |
|---|---|---|
| `Notifications.show(text: impl ToString)` | Shows a notification. |  |
| `Notifications.show_with(text: impl ToString, picture: NotificationPicture)` | Shows a notification with a picture. |  |
| `Notifications.alert(title: impl ToString, text: impl ToString)` | Opens an alert in the middle of the screen. |  |

## Packets

The messages between the client and the hotel. Use it only for what the rest of the API does not reach.

| Call | What it does | Permission |
|---|---|---|
| `Packets.send(name: Outgoing, body: &[u8])` | Sends a message, already written. `Outgoing::LookTo.send((4, 7))` is easier. | [packets](permissions.md#packets) |
| `Packets.block(name: PacketName)` | Stops a message while the plugin runs. `Incoming::PromoArticles.block()` does the same. | [packets](permissions.md#packets) |
| `Packets.unblock(name: PacketName)` | Lets it through again. | [packets](permissions.md#packets) |
| `Packets.simulate(name: Incoming, body: &[u8])` | Delivers a message to client modules as if it had arrived from the hotel, without sending it to the hotel or back through plugin packet interceptors. | [packets](permissions.md#packets) |

## Pets

The care and the orders of the pets of the room.

| Call | What it does | Permission |
|---|---|---|
| `Pets.ask_care(id: i32)` | Asks how a pet of the room is. It arrives at the event `pet_care`. `pet.ask_care()` does the same. |  |
| `Pets.scratch(id: i32)` | Scratches a pet. You can only do it some times each day: `Me.about()` says how many are left. `pet.scratch()` does the same. | [interact](permissions.md#interact) |
| `Pets.ask_orders(id: i32)` | Asks which orders a pet of the room knows. They arrive at the event `pet_orders`. `pet.ask_orders()` does the same. |  |
| `Pets.order(id: i32, order: PetOrder)` | Tells a pet of the room to do something, which everybody reads in the chat. `pet.order(PetOrder::Sit)` does the same. | [speak](permissions.md#speak) |

## Pointer

The pointer of the mouse.

| Call | What it does | Permission |
|---|---|---|
| `Pointer.target() -> Target` | What is under it. | [users](permissions.md#users) |
| `Pointer.tile() -> Option<Tile>` | The tile under it, when it is over the floor. |  |
| `Pointer.held() -> Held` | The keys that are held now: Ctrl, Alt and Shift. |  |
| `Pointer.click_tile(tile: impl Into<Tile>)` | Clicks a tile, like you would. `tile.click()` does the same. | [click](permissions.md#click) |
| `Pointer.turn_on_walk_behind_users()` | Enables walk-behind clicks on users while keeping them selectable for their infostand. |  |
| `Pointer.turn_off_walk_behind_users()` | Restores the room's click behaviour for users. |  |
| `Pointer.user_chooser_wired_click() -> bool` | Whether selecting a user in the User Chooser sends the click-user wired interaction. |  |
| `Pointer.set_user_chooser_wired_click(is_on: bool)` | Changes whether selecting a user in the User Chooser sends the click-user wired interaction. |  |
| `Pointer.reset_user_chooser_wired_click()` | Restores the default User Chooser click behaviour. |  |

## Progress

Your achievements, quests, daily tasks and tracks of prizes.

| Call | What it does | Permission |
|---|---|---|
| `Progress.ask_achievements()` | Asks for your achievements. They arrive in the event `achievements`. | [progress](permissions.md#progress) |
| `Progress.ask_quests()` | Asks for the quests there are now. They arrive in the event `quests`. | [progress](permissions.md#progress) |
| `Progress.ask_daily_tasks()` | Asks for the tasks of today. They arrive in the event `daily_tasks`. | [progress](permissions.md#progress) |
| `Progress.reward_tracks() -> Vec<RewardTrack>` | The tracks of prizes, once the hotel has said them. | [progress](permissions.md#progress) |
| `Progress.accept_quest(quest: i32)` | Begins a quest, by its number. | [quests](permissions.md#quests) |
| `Progress.cancel_quest()` | Leaves the quest you are doing. | [quests](permissions.md#quests) |

## Purse

Your money. A plugin can see it but never spend it.

| Call | What it does | Permission |
|---|---|---|
| `Purse.amount(currency: Currency) -> i32` | How much you have of a currency. `Currency::Diamonds.amount()` does the same. | [purse](permissions.md#purse) |
| `Purse.credits() -> i32` | Your credits. | [purse](permissions.md#purse) |
| `Purse.name_of(currency: Currency) -> String` | The name the hotel gives to a currency, in its language. |  |

## Random

Chance.

| Call | What it does | Permission |
|---|---|---|
| `Random.number(range: RangeInclusive<i32>) -> i32` | A number between two others, both included: `Random.number(1..=6)`. |  |
| `Random.chance(percent: u8) -> bool` | Whether something that happens this many times of every hundred happens now. |  |
| `Random.pick(list: &'a [T]) -> Option<&'a T>` | One of a list, when it has any. |  |
| `Random.shuffle(list: &mut [T])` | Mixes a list. |  |
| `Random.bits() -> u64` | Any number at all. `Random.number(1..=6)` is easier. |  |

## Room

The room where you are.

| Call | What it does | Permission |
|---|---|---|
| `Room.is_mine() -> bool` | Whether the room where you are is yours: `if Room.is_mine() { … }`. |  |
| `Room.can_build() -> bool` | Whether you can move the furni of the room where you are. |  |
| `Room.info() -> Option<RoomInfo>` | Its name, owner, size and what you can do in it. Nothing when you are not in a room. |  |
| `Room.go(id: i32)` | Goes to a room by its number. | [travel](permissions.md#travel) |
| `Room.go_home()` | Goes to your home room. | [travel](permissions.md#travel) |
| `Room.leave()` | Leaves the room, to the view of the hotel. | [travel](permissions.md#travel) |
| `Room.reload()` | Leaves the room and enters it again. | [travel](permissions.md#travel) |
| `Room.let_in(name: impl ToString)` | Lets somebody who rang at the door in, where you may. `bell.let_in()` does the same. | [moderate](permissions.md#moderate) |
| `Room.refuse(name: impl ToString)` | Does not let somebody who rang at the door in. `bell.refuse()` does the same. | [moderate](permissions.md#moderate) |
| `Room.height(tile: impl Into<Tile>) -> Option<f32>` | How high a tile is with what is on it. Nothing where there is no floor. |  |
| `Room.tiles() -> Vec<Tile>` | Every tile where there is floor. |  |
| `Room.bots() -> Vec<Bot>` | The bots of the room. |  |
| `Room.pets() -> Vec<Pet>` | The pets of the room. |  |
| `Room.can_like() -> bool` | Whether you can still like the room: once for each one, and never yours. |  |
| `Room.like()` | Likes the room, as the thumb of its tools does. | [interact](permissions.md#interact) |
| `Room.vote(vote: Vote)` | Answers the question that is open in the room. `question.vote(Vote::Like)` does the same. | [interact](permissions.md#interact) |
| `Room.way(from: impl Into<Tile>, to: impl Into<Tile>) -> Vec<Tile>` | The tiles somebody would step on to go from one to another, with the last one and without the first. It goes around the furni and the people, and is empty when there is no way. |  |
| `Room.floor_height(tile: impl Into<Tile>) -> Option<f32>` | How high the floor of a tile is, without what is on it. Nothing where there is no floor. |  |

## Scenery

How you see the room. Nobody else sees it, and everything goes back when the plugin stops.

| Call | What it does | Permission |
|---|---|---|
| `Scenery.paint(things: &Things, paint: &Paint)` | Paints some things. `Things::Users.hide()`, `user.tint(…)` and `furni.outline(…)` do the same. |  |
| `Scenery.clean(things: &Things)` | Takes away what was painted on some things. `Things::Users.clean()` does the same. |  |
| `Scenery.clean_all()` | Takes away everything the plugin painted, its ghosts, its lights, its air and its background. |  |
| `Scenery.light(color: Color, brightness: u8)` | Lights the room with a colour. The brightness goes from 0 (dark) to 255. |  |
| `Scenery.usual_light()` | Goes back to the light of the room. |  |
| `Scenery.background(color: Color)` | Changes the colour behind the room. |  |
| `Scenery.usual_background()` | Goes back to the background of the room. |  |
| `Scenery.hide_walls()` | Hides the walls, with what hangs on them. |  |
| `Scenery.show_walls()` | Shows the walls again. |  |
| `Scenery.hide_floor()` | Hides the floor. You can still walk on it. |  |
| `Scenery.show_floor()` | Shows the floor again. |  |
| `Scenery.show_ghost(code: impl ToString, tile: impl Into<Tile>, direction: Direction, state: i32)` | Shows a furni that only you see and nobody can touch, by its code. `class.show_ghost(…)` does the same. One of the wall hangs on the wall behind the tile: on the left one when it looks to the `East`, and on the right one to the `South`. |  |
| `Scenery.remove_ghosts()` | Takes away the ghosts of the plugin. |  |
| `Scenery.pretend(things: &Things, guise: Guise)` | Shows some things as something they are not. `user.pretend_dance(…)` and `furni.pretend_state(…)` do the same. |  |
| `Scenery.place_ghost(ghost: &Ghost) -> GhostId` | Puts a ghost in the room, with its height and its paint. `class.ghost(tile).show()` does the same. When the plugin has 5000, no more are seen. |  |
| `Scenery.change_ghost(id: GhostId, ghost: &Ghost)` | Makes a ghost like another one. `id.change(&ghost)` does the same. |  |
| `Scenery.remove_ghost(id: GhostId)` | Takes away one ghost. `id.remove()` does the same. |  |
| `Scenery.place_light(light: &Light) -> LightId` | Turns on a light. `Light::on(&user).show()` does the same. When the plugin has 60, no more are seen. Nothing is lit when the processor draws the client because there is no graphics card. |  |
| `Scenery.change_light(id: LightId, light: &Light)` | Makes a light like another one. `id.change(&light)` does the same. |  |
| `Scenery.remove_light(id: LightId)` | Turns off one light. `id.remove()` does the same. |  |
| `Scenery.remove_lights()` | Turns off the lights of the plugin. |  |
| `Scenery.set_atmosphere(atmosphere: &Atmosphere)` | Gives this air to the room: its darkness, its lamps and its colours. `atmosphere.show()` does the same. |  |
| `Scenery.usual_atmosphere()` | Goes back to the air the player has. |  |
| `Scenery.show_name(things: &Things, tag: NameTag, is_shown: bool)` | Writes one of the names of some users, bots or pets, or does not. `Things::Users.hide_name()` does the same. |  |
| `Scenery.cursor(things: &Things, cursor: Cursor)` | Changes the pointer while it is on some things. `Things::Pets.cursor(Cursor::Help)` does the same. |  |

## Shop

The shop. A plugin can look and open the window that asks whether to buy, but only the player can accept it.

| Call | What it does | Permission |
|---|---|---|
| `Shop.ask_pages()` | Asks for every page of the shop. They arrive in the event `shop_pages`. | [shop](permissions.md#shop) |
| `Shop.ask_offers(page: i32)` | Asks for what a page sells. It arrives in the event `shop_offers`. `page.ask_offers()` does the same. | [shop](permissions.md#shop) |
| `Shop.open(page: i32)` | Opens the shop on a page. `page.open()` does the same. |  |
| `Shop.open_offer(page: i32, offer: i32)` | Opens the shop on an offer. `offer.open()` does the same. |  |
| `Shop.ask_to_buy(page: i32, offer: i32)` | Opens the window that asks whether to buy an offer. Only the player can accept it. | [shop](permissions.md#shop) |
| `Shop.open_furni(furni: impl ToString) -> bool` | Opens the shop on what sells a furni, by its class or its name. It says whether the shop sells it. |  |

## SnowWar

The SnowWar game.

| Call | What it does | Permission |
|---|---|---|
| `SnowWar.current() -> Option<SnowWarMatch>` | How the match goes, when there is one. |  |
| `SnowWar.open()` | Opens the window of the game, to look for a match. |  |
| `SnowWar.leave()` | Leaves the arena and goes back to the room. |  |

## Sounds

The sounds of the client and the music of the room.

| Call | What it does | Permission |
|---|---|---|
| `Sounds.play(sound: Sound)` | Plays a sound once. `Sound::Respect.play()` does the same. |  |
| `Sounds.stop(sound: Sound)` | Stops a sound. `Sound::Respect.stop()` does the same. |  |
| `Sounds.volume(volume: Volume) -> u32` | How loud something is, from 0 to 100. `Volume::Music.percent()` does the same. |  |
| `Sounds.set_volume(volume: Volume, percent: u32)` | Changes how loud something is while the plugin runs, from 0 to 100. `Volume::Music.set(50)` does the same. |  |
| `Sounds.song() -> Option<Song>` | The song that plays in the room. |  |
| `Sounds.play_trax(song: impl ToString, from: f32)` | Plays a song written as in a sound machine, from a second of it: `Sounds.play_trax("1:4,8:2:1,8", 0.0)`. Only the player hears it, over the music of the room, and it stops with the plugin or when another one plays its own.  Each channel is its number and its samples with how many bars of 2 seconds they take: `1:4,8;0,2`. Sample 0 is silence, and so is one that does not exist. It has up to four channels of 10 minutes: what is beyond is not heard. |  |
| `Sounds.stop_trax()` | Stops the song of `play_trax`. |  |
| `Sounds.trax() -> Option<TraxState>` | How the song of `play_trax` goes. It is `None` when this plugin has not played any, or has stopped it. |  |
| `Sounds.trax_packs() -> Vec<TraxPack>` | The packs of samples of the sound machine, in the order of the Wired that plays them. |  |
| `Sounds.play_sample(sample: i32)` | Plays a sample of the sound machine once, by its number. Only the player hears it. Those of each pack are in `trax_packs`, and one that does not exist is not heard. |  |
| `Sounds.sample_seconds(sample: i32) -> Option<f32>` | How many seconds a sample of the sound machine lasts. It is known once it has been played. |  |

## Storage

Files of the plugin, for what is too large for its settings. They live in its own folder and have a common limit of 8 MB.

| Call | What it does | Permission |
|---|---|---|
| `Storage.save(name: impl ToString, value: &T) -> bool` | Saves a list, a table or anything else under a name: `Storage.save("looks.json", &self.looks)`. It says whether there was room. |  |
| `Storage.load(name: impl ToString) -> Option<T>` | What was saved under a name: `let looks: Vec<Look> = Storage.load("looks.json").unwrap_or_default();`. |  |
| `Storage.read_bytes(name: impl ToString) -> Option<Vec<u8>>` | The bytes of a file. |  |
| `Storage.write_bytes(name: impl ToString, bytes: &[u8]) -> bool` | Writes a whole file. It says whether there was room; a name can have letters, numbers, dashes, dots and `_`. |  |
| `Storage.delete(name: impl ToString)` | Deletes a file. |  |
| `Storage.names() -> Vec<String>` | The names of the files that are written. |  |

## Theme

The colours of the client. Everything goes back to how it was when the plugin stops.

| Call | What it does | Permission |
|---|---|---|
| `Theme.window_color(color: Option<Color>)` | Paints the frame of every window with a colour: `Theme.window_color(Some(Color::PINK))`. `None` gives back its own. |  |
| `Theme.window_opacity(percent: u8)` | How much the windows cover what is behind, from 20 to 100. |  |
| `Theme.bar_color(color: Option<Color>)` | Paints the bottom bar with a colour. `None` gives back its own. |  |
| `Theme.bar_opacity(percent: u8)` | How much the bottom bar covers what is behind, from 0 to 100. |  |
| `Theme.hide(part: ScreenPart)` | Hides a part of the screen. `ScreenPart::Information.hide()` does the same. |  |
| `Theme.show(part: ScreenPart)` | Shows a part of the screen again. `ScreenPart::Information.show()` does the same. |  |
| `Theme.header_color(color: Option<Color>)` | Paints the header of the windows that have one, such as the shop, the looks and the forums: `Theme.header_color(Some(Color::PINK))`. `None` gives back its own. |  |

## Trade

The trade with another user. `user.trade()` asks somebody for one.

| Call | What it does | Permission |
|---|---|---|
| `Trade.state() -> Option<TradeState>` | The open trade, with what each one offers. | [see_trade](permissions.md#see_trade) |
| `Trade.add(furni: &[i32])` | Adds furni of your inventory, by their number. `furni.offer()` does the same. | [trade](permissions.md#trade) |
| `Trade.remove(furni: i32)` | Takes back one of the furni you offer, by its number. | [trade](permissions.md#trade) |
| `Trade.accept()` | Accepts what is offered now. If something changes later it has to be accepted again. | [trade](permissions.md#trade) |
| `Trade.unaccept()` | Takes back your acceptance. | [trade](permissions.md#trade) |
| `Trade.confirm()` | Confirms it for good, once both have accepted. It cannot be undone. | [trade](permissions.md#trade) |
| `Trade.close()` | Closes it without exchanging anything. | [trade](permissions.md#trade) |

## Users

The users of the room and their profiles.

| Call | What it does | Permission |
|---|---|---|
| `Users.all() -> Vec<User>` | Everybody in the room, you included. | [users](permissions.md#users) |
| `Users.named(name: impl ToString) -> Option<User>` | The one with this name, in capitals or not. | [users](permissions.md#users) |
| `Users.with_id(id: i32) -> Option<User>` | The one with this account number. | [users](permissions.md#users) |
| `Users.selected() -> Option<User>` | The one that is selected. | [users](permissions.md#users) |
| `Users.ask_profile(id: i32)` | Asks the hotel for a profile without opening it. It arrives later at the event `profile`. | [users](permissions.md#users) |
| `Users.ask_badges(id: i32)` | Asks the hotel for the badges somebody wears. They arrive later at the event `badges`. | [users](permissions.md#users) |
| `Users.open_profile(id: i32)` | Opens the window of a profile. |  |
| `Users.respect(id: i32)` | Gives one of your respects of today. | [interact](permissions.md#interact) |
| `Users.trade(index: i32)` | Asks to trade with the one with this place in the room. | [interact](permissions.md#interact) |
| `Users.ask_as_friend(id: i32, name: impl ToString)` | Asks somebody to be your friend. | [interact](permissions.md#interact) |
| `Users.ignore(id: i32)` | Stops seeing what somebody says. | [interact](permissions.md#interact) |
| `Users.stop_ignoring(id: i32)` | Sees again what somebody says. | [interact](permissions.md#interact) |
| `Users.kick(id: i32)` | Kicks somebody out of the room, where you may. | [moderate](permissions.md#moderate) |
| `Users.mute(id: i32, minutes: u32)` | Mutes somebody for some minutes, where you may. | [moderate](permissions.md#moderate) |
| `Users.ban(id: i32, time: BanTime)` | Bans somebody from the room, where you may. | [moderate](permissions.md#moderate) |
| `Users.give_rights(id: i32)` | Gives somebody rights in your room. | [moderate](permissions.md#moderate) |
| `Users.take_rights(id: i32)` | Takes the rights of somebody in your room away. | [moderate](permissions.md#moderate) |

## Web

Pages of the internet. Only those of the hosts written in the permission `web` of its `Cargo.toml`, with `https`, and only with the methods and headers it lists there.

| Call | What it does | Permission |
|---|---|---|
| `Web.send(address: impl ToString, value: &T)` | Sends something to a page as JSON. What it answers arrives in the event `web_page`. | [web](permissions.md#web) |
| `Web.ask(address: impl ToString)` | Asks for a page. What it answers arrives in the event `web_page`. | [web](permissions.md#web) |
| `Web.send_json(address: impl ToString, json: impl ToString)` | Sends a text of JSON to a page. `Web.send(address, &value)` is easier. | [web](permissions.md#web) |
| `Web.open(address: impl ToString)` | Opens a page in the browser of the computer, if the player accepts it. It can be of any host, with `https` or `http`. |  |
| `Web.request(request: &Request)` | Sends a whole request, made with `Request::get(…)` or another of its methods. The answer arrives in the event `web_reply`, with its number, its text and its headers, also when the page says no. | [web](permissions.md#web) |

## Windows

The windows and the questions.

| Call | What it does | Permission |
|---|---|---|
| `Windows.open_page(page: Page)` | Opens a window of the client. `Page::Inventory.open()` does the same. |  |
| `Windows.close_page(page: Page)` | Closes a window of the client. `Page::Inventory.close()` does the same. |  |
| `Windows.is_page_open(page: Page) -> bool` | Whether a window of the client is open. `Page::Inventory.is_open()` does the same. |  |
| `Windows.show(window: impl ToString, shown: bool)` | Shows or hides a window of the plugin, by its name. `Self::PANEL.open()` does the same. |  |
| `Windows.confirm(question: impl ToString)` | Asks a question that is answered with yes or no. The answer arrives in the event `answered`. |  |
| `Windows.ask(question: impl ToString, first: impl ToString)` | Asks the user to write something, with this text already there. It arrives in the event `answered`. |  |
| `Windows.unlock_page(page: Page)` | Lets a window of the client open always. `Page::FurniList.unlock()` does the same. |  |
| `Windows.lock_page(page: Page)` | Gives a window of the client its conditions back. `Page::FurniList.lock()` does the same. |  |
| `Windows.page_size(page: Page) -> Option<(u32, u32)>` | How wide and high a window of the client is, when it is open. `Page::FloorEditor.size()` does the same. |  |
| `Windows.resize_page(page: Page, width: u32, height: u32)` | Changes the size of a window of the client that is open. `Page::FloorEditor.resize(900, 700)` does the same. |  |

## Wired

The wired of the room.

| Call | What it does | Permission |
|---|---|---|
| `Wired.toggle_menu()` | Opens the menu of the wired, or closes it. |  |
| `Wired.waits_for_clicks() -> bool` | Whether the room has a wired that waits for clicks on users. |  |
| `Wired.variables() -> Vec<WiredVariable>` | The variables of the room. Only the ones the client has already asked for, such as when its menu is opened. |  |
| `Wired.furni_values(id: FurniId) -> Vec<FurniValue>` | The values written in a furni that the client shows about it. |  |
| `Wired.values(owner: WiredOwner) -> Vec<WiredValue>` | The values of the room, a user or a furni that the client knows: those it shows over them and those that were asked for. `user.wired_values()` and `furni.wired_values()` do the same. |  |
| `Wired.ask_variables()` | Asks the hotel for the variables of the room, where you may see its wired. They arrive at the event `wired_variables`. |  |
| `Wired.ask_values(owner: WiredOwner)` | Asks the hotel for all the values of the room, a user or a furni, where you may see its wired. They arrive at the event `wired_values`. |  |
| `Wired.can_edit() -> bool` | Whether you may change the wired of the room. |  |
| `Wired.set_value(owner: WiredOwner, variable: impl ToString, value: i32)` | Changes what a variable is worth for the room, a user or a furni, where you may change the wired: one of the room, or one of the hotel, such as the altitude of a furni. The variable is said by its name, once the client knows the variables (`Wired.ask_variables()`), or by its number. `user.set_wired_value(…)` and `furni.set_wired_value(…)` do the same. | [wired](permissions.md#wired) |
| `Wired.ask_box(furni: FurniId)` | Asks the hotel how a box of the wired is set up, without opening its window, where you may change the wired. It arrives at the event `wired_box`. |  |
| `Wired.set_up(furni: FurniId, change: &WiredChange)` | Sets a box of the wired up, as its window does, and saves it. What came of it arrives at the event `wired_box`. You can ask for hundreds together: the client sends them little by little. | [wired](permissions.md#wired) |
| `Wired.box_of(furni: FurniId) -> Option<WiredAnswer>` | What came of the last time a box was read or set up. Nothing while the hotel has not answered. |  |
| `Wired.ask_load()` | Asks the hotel how much work the wired of the room are and what its limits are, where you may see them. It arrives at the event `wired_load`. |  |
| `Wired.ask_errors()` | Asks the hotel what has failed in the wired of the room, where you may see them. It arrives at the event `wired_errors`. |  |

## Client

Client settings and behaviours. Changes the player makes to settings win over plugin overrides.

| Call | What it does | Permission |
|---|---|---|
| `Client.is_on(setting: ClientSetting) -> bool` | Whether a setting is on now. `ClientSetting::FollowAvatar.is_on()` does the same. |  |
| `Client.set(setting: ClientSetting, is_on: bool)` | Changes a setting while the plugin runs. `ClientSetting::FollowAvatar.turn_off()` does the same. |  |
| `Client.reset(setting: ClientSetting)` | Leaves a setting as the player has it. `ClientSetting::FollowAvatar.reset()` does the same. |  |

## FloorEditor

The editor of the floor of the room. `Page::FloorEditor` opens it.

| Call | What it does | Permission |
|---|---|---|
| `FloorEditor.plan() -> Option<FloorPlan>` | What is drawn in the editor now, or nothing when it is closed. |  |
| `FloorEditor.set_plan(plan: &FloorPlan)` | Changes what is drawn in the editor. The room only changes when it is saved. The tiles with furni stay as they are, and a plan that is larger than the hotel accepts is left out. |  |
| `FloorEditor.taken() -> Vec<Tile>` | The tiles that have furni on them, which nobody can change in the editor: `set_plan` leaves them as they are. It is empty when the editor is closed, and until the hotel says which ones they are. |  |
| `FloorEditor.can_save() -> bool` | Whether what is drawn can be saved: the editor is open and the hotel lets the player save it. |  |
| `FloorEditor.save()` | Saves what is drawn, as the button of the editor does. Only right after the user clicks something in a window of the plugin, and once for each click: any other time nothing happens. What `set_plan` draws in that same click is not saved until the next one, so that the user sees it before. The room changes for everybody. | [floor](permissions.md#floor) |

## FriendBar

The bar with your friends, at the bottom. Everything goes back to how it was when the plugin stops.

| Call | What it does | Permission |
|---|---|---|
| `FriendBar.arrange(plan: impl FnOnce(&mut BarPlan))` | Decides which tabs the bar has and in which order: `FriendBar.arrange(\|bar\| { bar.friend(best); bar.rest(); });`. Call it again when something changes. With nothing inside, the bar is as always. No friend is lost: those you do not place and no tab holds go at the end. When two plugins arrange it, the one that did it last is seen, and the other one comes back when it stops. | [friends](permissions.md#friends) |
| `FriendBar.set_tabs(tabs: &[BarTab])` | What `FriendBar.arrange(…)` does, with the tabs already made. | [friends](permissions.md#friends) |

## Ai

The AI of the services the player has connected. What it can do is what the plugin lets it: its methods with `#[tool]` and the groups of each talk. The plugin never sees a key.

| Call | What it does | Permission |
|---|---|---|
| `Ai.ask(talk: &Talk)` | Says something to the AI. What it answers arrives in the event `ai_reply`, and each tool it uses in `ai_tool`. A talk with the same name goes on where it was. Its tools can look at everything the plugin can, but what others notice, such as moving a furni or speaking, is left out: `automate` is for that. |  |
| `Ai.number(furni: &Furni) -> String` | The short number by which the AI knows a furni, to give it in the answer of a tool of yours. A tool that receives a `Furni` understands it. |  |
| `Ai.automate(talk: &Talk)` | The same as `ask`, and its tools can also do things in the name of the player, such as moving furni, without a click for each one. Give the player a way to stop it, with `Ai.stop(…)`. |  |
| `Ai.is_ready() -> bool` | Whether the player has chosen a model that this plugin can use. If not, `Ai.choose()` opens the window for it. |  |
| `Ai.choose()` | Opens the window where the player connects services and chooses the model of this plugin. |  |
| `Ai.stop(talk: impl ToString)` | Stops the answer that a talk waits for. What was said stays. | [ai](permissions.md#ai) |
| `Ai.forget(talk: impl ToString)` | Forgets a talk, so that the next time it begins again. It is also how its instructions and its tools are changed. | [ai](permissions.md#ai) |
| `Ai.is_thinking(talk: impl ToString) -> bool` | Whether a talk waits for an answer. |  |
| `Ai.models() -> Vec<AiModel>` | The models of the services the player has connected, to offer them in a menu of yours. `Talk::model` asks for one. | [ai](permissions.md#ai) |
| `Ai.model() -> Option<AiModel>` | The model this plugin uses when a talk asks for none. | [ai](permissions.md#ai) |
| `Ai.progress(talk: impl ToString) -> Option<AiProgress>` | What a talk is doing now, to show it your way: `Talk::shows_itself`. Nothing when it waits for no answer. |  |

## Plugins

The other plugins of the client.

| Call | What it does | Permission |
|---|---|---|
| `Plugins.search(words: impl ToString) -> PluginSearch` | Finds what installed plugins can do, from their commands, menus, windows and panels, and the plugins of the shop that match. An empty text gives the first ones. | [plugins](permissions.md#plugins) |
| `Plugins.run(plugin: impl ToString, action: impl ToString, words: impl ToString) -> PluginAnswer` | Runs a command or a menu entry of another installed plugin with its parameters, and gives what it shows or notifies. It needs `Ai.automate`. | [plugins](permissions.md#plugins) |
| `Plugins.read(plugin: impl ToString, action: impl ToString, given: impl ToString) -> PluginAnswer` | Reads a window or a panel of another installed plugin as text, with a number for each control. It needs the permission `plugins`. | [plugins](permissions.md#plugins) |
| `Plugins.touch(plugin: impl ToString, action: impl ToString, given: impl ToString, control: u32, change: impl ToString) -> PluginAnswer` | Presses, writes or chooses in one of the controls of a window or a panel of another installed plugin, and gives it again as text. It needs `Ai.automate`. | [plugins](permissions.md#plugins) |
