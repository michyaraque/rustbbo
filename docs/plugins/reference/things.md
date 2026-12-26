# The things of the client

This page is written from the code. Do not change it by hand.

What the calls and the events give you, with its fields and what can be done with it. A thing is a picture of the moment when you asked: it does not change on its own.

[Achievement](#achievement) · [Atmosphere](#atmosphere) · [BannedUser](#banneduser) · [Bot](#bot) · [Collectible](#collectible) · [Collection](#collection) · [CollectorScore](#collectorscore) · [Color](#color) · [CommandInfo](#commandinfo) · [DailyTask](#dailytask) · [Date](#date) · [Day](#day) · [Effect](#effect) · [FoundList](#foundlist) · [FoundRoom](#foundroom) · [Friend](#friend) · [FriendRequest](#friendrequest) · [Furni](#furni) · [FurniClass](#furniclass) · [FurniId](#furniid) · [FurniShape](#furnishape) · [FurniValue](#furnivalue) · [Garment](#garment) · [GarmentChoice](#garmentchoice) · [GarmentColor](#garmentcolor) · [Ghost](#ghost) · [GhostId](#ghostid) · [GroupEntry](#groupentry) · [Guise](#guise) · [HandItem](#handitem) · [Held](#held) · [InRoom](#inroom) · [Index](#index) · [Light](#light) · [LightId](#lightid) · [Look](#look) · [MarketDay](#marketday) · [MarketOffer](#marketoffer) · [MarketSearch](#marketsearch) · [Mood](#mood) · [Myself](#myself) · [Named](#named) · [NotificationPicture](#notificationpicture) · [Offer](#offer) · [OwnEffect](#owneffect) · [OwnedBadge](#ownedbadge) · [OwnedBot](#ownedbot) · [OwnedFurni](#ownedfurni) · [OwnedKind](#ownedkind) · [OwnedPet](#ownedpet) · [Paint](#paint) · [Painted](#painted) · [PastLine](#pastline) · [Pet](#pet) · [Photo](#photo) · [Price](#price) · [Quest](#quest) · [RewardTrack](#rewardtrack) · [RightsHolder](#rightsholder) · [RoomInfo](#roominfo) · [RoomSettings](#roomsettings) · [Sale](#sale) · [ShopPage](#shoppage) · [ShownGroup](#showngroup) · [SnowWarMatch](#snowwarmatch) · [Song](#song) · [Spot](#spot) · [Target](#target) · [Things](#things) · [Tile](#tile) · [Timer](#timer) · [TradeSide](#tradeside) · [TradeState](#tradestate) · [TradedFurni](#tradedfurni) · [User](#user) · [WiredOwner](#wiredowner) · [WiredValue](#wiredvalue) · [WiredVariable](#wiredvariable)

## Achievement

An achievement and how far you are.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name, in the language of the hotel. |
| `badge: String` | The code of the badge of the level you are trying to get. |
| `category: String` | The code of its group. |
| `level: i32` | The level you are trying to get. |
| `levels: i32` | How many levels it has. |
| `done: i32` | What you have done of this level. |
| `needed: i32` | What this level needs. |
| `is_finished: bool` | Whether you have its last level. |

## Atmosphere

The air of the room, only for you: `Atmosphere::new().ambient(Color::BLUE, 90).contrast(110).show()`. What is not said stays as the player has it.

| Method | What it does |
|---|---|
| `Atmosphere::new() -> Self` | The one the player has. |
| `ambient(color: Color, brightness: u8) -> Self` | The light where no lamp reaches: its colour, and from 0 (dark) to 255. The lamps shine over it. |
| `lamps(percent: u8) -> Self` | How strong the lamps of the room are: 100 is as usual, 0 turns them off and 200 is the most. |
| `halo(percent: u8) -> Self` | How much what shines glows around it, from 0 to 200. |
| `brightness(percent: u8) -> Self` | The brightness of the picture: 100 is as usual, up to 200. |
| `contrast(percent: u8) -> Self` | The contrast of the picture: 100 is as usual, up to 200. |
| `saturation(percent: u8) -> Self` | How vivid the colours are: 100 is as usual, 0 is black and white and 200 is the most. |
| `tint(color: Color) -> Self` | The picture seen as through a glass of this colour. |
| `vignette(percent: u8) -> Self` | How dark the edges of the screen are, from 0 to 100. |
| `over(last: Self) -> Self` | This one with what another one says over it. |
| `show()` | Gives this air to the room. `Scenery.usual_atmosphere()` goes back to the one of the player. |

## BannedUser

Somebody who may not enter your room.

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |

| Method | What it does | Permission |
|---|---|---|
| `unban()` | Lets them enter again. | [moderate](permissions.md#moderate) |

## Bot

A bot of the room, as it was when you asked.

It also has the methods of [InRoom](things.md#inroom) and [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `index: i32` | Its place in the room, which changes every time it enters. |
| `id: i32` | Its number. |
| `name: String` | Its name. |
| `motto: String` | Its motto. |

## Collectible

Something of a collection.

| Field | What it is |
|---|---|
| `name: String` | Its name, in the language of the hotel. |
| `score: u32` | The points it gives. |
| `amount: u32` | How many you have. |
| `rarity: String` | How rare it is, as the hotel says it. |

## Collection

A collection and what you have of it.

| Field | What it is |
|---|---|
| `name: String` | Its name. |
| `items: Vec<Collectible>` | Everything it has, what you do not have too. |
| `score: u32` | The points you have in it. |
| `total_score: u32` | The points of the whole collection. |
| `has_prize: bool` | Whether it has a prize for you that you have not taken. |

| Method | What it does |
|---|---|
| `collected() -> usize` | How many different things of it you have. |
| `is_complete() -> bool` | Whether you have all of it. |
| `missing() -> impl Iterator<Item = &Collectible>` | What you do not have. |

## CollectorScore

How good a collector you are.

| Field | What it is |
|---|---|
| `score: u32` | The points you have now. |
| `highest: u32` | The most points you have had. |
| `level: u32` | Your level. |

## Color

A colour: `Color::RED`, `Color::rgb(255, 128, 0)`.

| Constant | What it is |
|---|---|
| `Color::BLACK` | Black. |
| `Color::WHITE` | White. |
| `Color::RED` | Red. |
| `Color::ORANGE` | Orange. |
| `Color::YELLOW` | Yellow. |
| `Color::GREEN` | Green. |
| `Color::BLUE` | Blue. |
| `Color::PURPLE` | Purple. |
| `Color::PINK` | Pink. |
| `Color::GREY` | Grey. |

| Method | What it does |
|---|---|
| `Color::named(text: &str) -> Option<Self>` | The colour with this name in English, or with this code: `Color::named("#ff8000")`. |
| `Color::rgb(red: u8, green: u8, blue: u8) -> Self` | A colour by its amount of red, green and blue, each from 0 to 255. |

## CommandInfo

A command that can be written in the chat.

| Field | What it is |
|---|---|
| `name: String` | How it is written, without the colon. |
| `description: String` | What it does. |
| `plugin: Option<String>` | The plugin it belongs to, or none when it is of the client. |

## DailyTask

A daily task and how far you are.

| Field | What it is |
|---|---|
| `id: i64` | Its number. |
| `code: String` | Its code, the same in every hotel. |
| `done: i32` | What you have done. |
| `needed: i32` | What it needs. |
| `state: TaskState` | Whether it is done. |
| `time_left: Duration` | The time it has left. |

## Date

A date and a time, as the clock of the computer shows them.

| Field | What it is |
|---|---|
| `year: i16` | The year, with its four digits. |
| `month: u8` | From 1 to 12. |
| `day: u8` | From 1 to 31. |
| `weekday: Weekday` | The day of the week. |
| `hour: u8` | From 0 to 23. |
| `minute: u8` | From 0 to 59. |
| `second: u8` | From 0 to 59. |

## Day

A day, without its time. The one that comes before is less than the one that comes after, and written as a text it is `2025-03-14`. The first value of a setting is before every other day.

| Field | What it is |
|---|---|
| `year: i16` | The year, with its four digits. |
| `month: u8` | From 1 to 12. |
| `day: u8` | From 1 to 31. |

## Effect

An effect of an avatar.

| Field | What it is |
|---|---|
| `number: u32` | Its number. |
| `name: String` | Its name. |

| Method | What it does | Permission |
|---|---|---|
| `Effect::named(name: impl ToString) -> Option<Self>` | The one with this name, in capitals or not. |  |
| `Effect::search(words: impl ToString) -> Vec<Self>` | The ones whose name has these words, in capitals or not. |  |
| `Effect::numbered(number: u32) -> Self` | The one with this number. |  |
| `Effect::all() -> Vec<Self>` | Every one that has a name in this hotel. |  |
| `wear()` | Puts it on, when it is one of yours. `Me.use_effect(None)` takes it off. To see one you do not have, use `Things::Me.pretend_effect(&effect)`. | [look](permissions.md#look) |

## FoundList

Some rooms under the same title.

| Field | What it is |
|---|---|
| `code: String` | The name the hotel gives to the list, always the same: `popular`. |
| `title: String` | The title, when it is not one of the usual ones. |
| `rooms: Vec<FoundRoom>` | The rooms, in the order they are shown. |

## FoundRoom

A room of the navigator.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name. |
| `description: String` | What its owner says about it. |
| `owner: String` | The name of its owner. |
| `users: i32` | How many people are inside. |
| `most_users: i32` | How many people fit. |
| `score: i32` | The likes it has. |
| `tags: Vec<String>` | Its tags. |
| `door: Door` | Who can enter. |
| `group: Option<String>` | The name of its group. |

| Method | What it does | Permission |
|---|---|---|
| `enter()` | Goes to it. | [travel](permissions.md#travel) |

## Friend

A friend of yours.

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |
| `motto: String` | Their motto. |
| `look: Look` | How they look. |
| `is_online: bool` | Whether they are in the hotel now. |
| `can_be_followed: bool` | Whether you may go where they are. |
| `relationship: Option<Relationship>` | What they are to you, when you have said it. |

| Method | What it does | Permission |
|---|---|---|
| `send(text: impl ToString)` | Sends them a private message. | [messages](permissions.md#messages) |
| `open_chat()` | Opens the conversation with them. |  |
| `follow()` | Goes to the room where they are. | [friends](permissions.md#friends) |
| `invite(text: impl ToString)` | Invites them to the room where you are. | [messages](permissions.md#messages) |
| `set_relationship(relationship: Option<Relationship>)` | Says what they are to you, or forgets it with `None`. | [friends](permissions.md#friends) |
| `remove()` | Takes them out of your list. | [friends](permissions.md#friends) |
| `open_profile()` | Opens their profile. |  |
| `ask_profile()` | Asks the hotel for their profile. It arrives later at the event `profile`. | [users](permissions.md#users) |

## FriendRequest

Somebody asks to be your friend.

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |

| Method | What it does | Permission |
|---|---|---|
| `accept()` | Says yes. | [friends](permissions.md#friends) |
| `decline()` | Says no. | [friends](permissions.md#friends) |

## Furni

A furni of the room, as it was when you asked.

It also has the methods of [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `id: FurniId` | What tells it from the others. |
| `class: FurniClass` | What it is. |
| `owner: String` | The name of its owner. |
| `owner_id: i32` | The number of the account of its owner. |
| `tile: Option<Tile>` | Its tile, when it is on the floor. |
| `height: f32` | How high it is, in tiles. |
| `direction: Direction` | Where it looks. |
| `state: i32` | Its state: off or on, the number of a dice… |

| Method | What it does | Permission |
|---|---|---|
| `wired_values() -> Vec<WiredValue>` | The values of the wired it has, among those the client knows. |  |
| `ask_wired_values()` | Asks the hotel for the values of the wired it has. They arrive at the event `wired_values`. |  |
| `set_wired_value(variable: impl ToString, value: i32)` | Changes one of the values of the wired it has: `Wired.set_value` tells more. | [wired](permissions.md#wired) |
| `photo() -> Option<Photo>` | The photo it shows. Nothing when it is not one, or when only the hotel knows what it has. |  |
| `use_it()` | Uses it, like a double click: turns on a lamp, throws a dice, opens its window… | [furni](permissions.md#furni) |
| `click()` | Clicks it once. | [click](permissions.md#click) |
| `walk_to()` | Walks to its tile. It does nothing with a furni of the wall. | [walk](permissions.md#walk) |
| `move_to(tile: impl Into<Tile>)` | Moves it to another tile, when you have rights. | [furni](permissions.md#furni) |
| `turn()` | Turns it to the next direction, when you have rights. | [furni](permissions.md#furni) |
| `pick_up()` | Picks it up, when it is yours or you can. | [furni](permissions.md#furni) |
| `now() -> Option<Self>` | How it is now, when it is still in the room. |  |

## FurniClass

A kind of furni of the hotel: `FurniClass::named("…")` finds it.

It also has the methods of [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `code: String` | Its code, which is the same in every hotel. |
| `name: String` | Its name in this hotel. |
| `on_wall: bool` | Whether it hangs on a wall. |
| `width: u8` | How many tiles it measures from left to right. |
| `length: u8` | How many tiles it measures from back to front. |
| `can_sit: bool` | Whether an avatar can sit on it. |
| `can_lie: bool` | Whether an avatar can lie on it. |
| `can_walk: bool` | Whether an avatar can walk over it. |
| `colors: Vec<Color>` | Its own colours. |

| Method | What it does |
|---|---|
| `FurniClass::named(name: impl ToString) -> Option<Self>` | The one with this name or this code, in capitals or not. |
| `FurniClass::search(words: impl ToString) -> Vec<Self>` | The ones whose name has these words, 100 at most. |
| `is_called(name: &str) -> bool` | Whether this is its name or its code, in capitals or not. |
| `in_room() -> Vec<Furni>` | The furni of this kind that are in the room. |
| `shape() -> Option<FurniShape>` | How high it is and where it can look. Nothing when it is not a kind of the hotel. |
| `show_ghost(tile: impl Into<Tile>, direction: Direction, state: i32)` | Shows one in the room that only you see and nobody can touch. It goes away with `remove_ghosts`, when you leave the room or when the plugin stops. One of the wall hangs on the wall behind the tile: on the left one when it looks to the `East`, and on the right one to the `South`. `ghost` also chooses its height and how it is seen. |
| `ghost(tile: impl Into<Tile>) -> Ghost` | Begins one that only you see: `class.ghost(tile).height(1.5).opacity(50).outline(Color::GREEN).show()`. |

## FurniId

What tells a furni from the others of the room.

| Field | What it is |
|---|---|
| `number: i32` | Its number. |
| `on_wall: bool` | Whether it hangs on a wall. A furni of the floor can have the same number. |

## FurniShape

How a kind of furni is.

| Field | What it is |
|---|---|
| `height: f32` | How much it raises what is put on it, in tiles. |
| `directions: Vec<Direction>` | Where it can look, in the order in which it turns. It is empty until the client has its pictures, which it has when there is one in the room. |

## FurniValue

A value written in a furni.

| Field | What it is |
|---|---|
| `name: String` | Its name. |
| `value: String` | What it is worth. |

## Garment

What an avatar wears in a part of the body.

| Field | What it is |
|---|---|
| `part: LookPart` | Where it goes. |
| `number: u32` | The number of the garment among those of its part. |
| `colors: Vec<u32>` | The numbers of its colours, one for each area that can be coloured. `Looks.colors(part)` lists them. |

## GarmentChoice

A garment that can be chosen for a part of the look.

| Field | What it is |
|---|---|
| `number: u32` | The number of the garment. |
| `colors: u32` | How many areas can be coloured. |
| `needs_club: bool` | Whether it needs the club. |
| `is_sold: bool` | Whether it has to be bought, or earned, before it is worn. |

## GarmentColor

A colour that can be chosen for a part of the look.

| Field | What it is |
|---|---|
| `number: u32` | The number of the colour, the one that goes in `Garment::colors`. |
| `color: Color` | How it looks. |
| `needs_club: bool` | Whether it needs the club. |

## Ghost

A furni that is not there: only you see it and nobody can touch it. `class.ghost(tile)` begins one and `show` puts it in the room. It goes away when you leave the room or when the plugin stops.

| Method | What it does |
|---|---|
| `Ghost::new(code: impl ToString, tile: impl Into<Tile>) -> Self` | One with this code, on this tile and looking to the `South`. One of the wall hangs on the wall behind the tile. |
| `direction(direction: Direction) -> Self` | Where it looks. One of the wall hangs on the left wall when it looks to the `East`, and on the right one to the `South`. |
| `state(state: i32) -> Self` | Its state, such as on or open. |
| `height(height: f32) -> Self` | How high it is, in tiles, like the height of a `Furni`. Without it, it stands on what there is on the tile. Not for the ones of the wall. |
| `opacity(percent: u8) -> Self` | How solid it is, from 0 (it cannot be seen) to 100. |
| `tint(color: Color) -> Self` | Seen as through a glass of this colour. |
| `outline(color: Color) -> Self` | With a line of this colour around it. |
| `paint(paint: Paint) -> Self` | Painted like this. What the paint does not say stays as it was. |
| `show() -> GhostId` | Puts it in the room. What it gives back moves it, changes it or takes it away. |

## GhostId

A ghost that is in the room.

| Method | What it does |
|---|---|
| `change(ghost: &Ghost)` | Makes it like this other one, also in another place. |
| `remove()` | Takes it away. |

## GroupEntry

A group of the list of somebody.

| Field | What it is |
|---|---|
| `id: i32` | The number of the group. |
| `name: String` | Its name. |
| `badge: String` | The code of its badge. |
| `is_favourite: bool` | Whether it is the one they show. |
| `owner: i32` | The account number of its owner. |
| `has_forum: bool` | Whether it has a forum. |

## Guise

Something the client shows of a thing instead of what the hotel says: `user.pretend(Guise::Dance(Dance::Rollie))`.

| One of | What it is |
|---|---|
| `Direction(Direction)` | Looking to this side. For users, bots and the furni of the floor. |
| `Dance(Dance)` | Dancing, or still with `Dance::Stop`. For users and bots. |
| `State(i32)` | In this state, such as a lamp that is on. For furni. |

## HandItem

What an avatar holds in the hand.

| Field | What it is |
|---|---|
| `number: u32` | Its number. |
| `name: String` | Its name. |

| Method | What it does |
|---|---|
| `HandItem::named(name: impl ToString) -> Option<Self>` | The one with this name, in capitals or not. |
| `HandItem::search(words: impl ToString) -> Vec<Self>` | The ones whose name has these words, in capitals or not. |
| `HandItem::numbered(number: u32) -> Self` | The one with this number. |
| `HandItem::all() -> Vec<Self>` | Every one that has a name in this hotel. |

## Held

The keys that are held while something happens.

| Field | What it is |
|---|---|
| `ctrl: bool` | The Ctrl key, Cmd on a Mac. |
| `alt: bool` | The Alt key, Option on a Mac. |
| `shift: bool` | The Shift key. |

| Method | What it does |
|---|---|
| `is_none() -> bool` | Whether none of them is held. |

## InRoom

What a user, a bot and a pet of the room have in common.

| Method | What it does | Permission |
|---|---|---|
| `spot() -> Option<Spot>` | Where it is now and where it looks. Nothing when it has left. |  |
| `click()` | Clicks it once, like you would. | [click](permissions.md#click) |
| `look_at()` | Turns your avatar to look at it. | [walk](permissions.md#walk) |
| `follow()` | Makes the camera go with it. `Camera.stop_following()` leaves it. |  |
| `way_to(tile: impl Into<Tile>) -> Vec<Tile>` | The tiles it would step on to get to one, from where its step ends when it is walking. It goes around the furni and the people, and is empty when there is no way. `Room.way(from, to)` is the one between two tiles. |  |
| `walk_ahead(way: &[Tile])` | Shows it walking over these tiles before the hotel says so. Only you see it. It goes two tiles ahead at most, follows the hotel when it takes another way, and goes back when a second passes without an answer. |  |
| `give_hand_item()` | Gives it what you have in your hand. A bot does not take anything. | [interact](permissions.md#interact) |

## Index

The place in the room of a user, a bot or a pet: `user.index`.

## Light

A light that only you see: `Light::on((4, 7)).color(Color::ORANGE).show()`. It lights the floor, the walls, the furni and the users around it, and follows the user or the furni it is on. It goes away when you leave the room or when the plugin stops.

| Method | What it does |
|---|---|
| `Light::on(place: impl Into<Anchor>) -> Self` | A white one on a tile, a user, a bot, a pet or a furni: `Light::on(&user)`. A corner has no light. |
| `color(color: Color) -> Self` | Its colour. |
| `strength(percent: u8) -> Self` | How strong it is: 100 is like a lamp, 0 is off and 200 is the most. |
| `reach(tiles: f32) -> Self` | How far it reaches, in tiles, up to 12. |
| `height(tiles: f32) -> Self` | How high it is over what it is on, in tiles. |
| `flicker(percent: u8) -> Self` | How much it trembles, like a flame, from 0 to 100. |
| `show() -> LightId` | Turns it on. What it gives back moves it, changes it or turns it off. |

## LightId

A light that is in the room.

| Method | What it does |
|---|---|
| `change(light: &Light)` | Makes it like this other one, also in another place. |
| `remove()` | Turns it off. |

## Look

How an avatar looks.

| Field | What it is |
|---|---|
| `figure: String` | The code of its parts and colours, to save it or to share it. |
| `gender: Gender` | The gender of its clothes. |

| Method | What it does |
|---|---|
| `Look::new(figure: &str, gender: Gender) -> Self` | The look with this code: `Look::new("hd-180-1.ch-210-66", Gender::Male)`. |
| `garments() -> Vec<Garment>` | Everything it wears. |
| `garment(part: LookPart) -> Option<Garment>` | What it wears in a part. |
| `put_on(garment: Garment)` | Puts a garment on, in the place of the one that was there. |
| `take_off(part: LookPart)` | Takes off what it wears in a part. |
| `recolor(part: LookPart, colors: &[u32])` | Changes the colours of what it wears in a part, by their numbers. |
| `take_from(other: &Look, parts: &[LookPart])` | Takes some parts of another look: `look.take_from(&user.look, &[LookPart::Hair])`. |

## MarketDay

One day of the price of a furni.

| Field | What it is |
|---|---|
| `ago: i32` | How many days ago. |
| `average: i32` | In credits. |
| `sold: i32` | How many were sold. |

## MarketOffer

A furni of the marketplace, with its cheapest offer.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name, in the language of the hotel. |
| `class: String` | The name of its kind, the same in every hotel. |
| `is_wall: bool` | Whether it hangs on the wall. |
| `price: i32` | In credits. |
| `average: i32` | What it has cost these last days, in credits. |
| `count: i32` | How many are for sale. |

| Method | What it does | Permission |
|---|---|---|
| `ask_prices()` | Asks how its price has changed. It arrives in the event `market_prices`. | [shop](permissions.md#shop) |

## MarketSearch

What to look for in the marketplace: `MarketSearch::named("throne")`.

| Field | What it is |
|---|---|
| `name: String` | What to look for in the names. |
| `least: Option<i32>` | The lowest price, or any. |
| `most: Option<i32>` | The highest price, or any. |
| `order: MarketOrder` | Which ones come first. |

| Method | What it does |
|---|---|
| `MarketSearch::named(name: impl Into<String>) -> Self` | Anything with this in its name, the cheapest first. |

## Mood

One of the three lights the dimmer of a room keeps.

| Field | What it is |
|---|---|
| `place: u32` | Which one: 1, 2 or 3. |
| `color: Color` | Its colour. |
| `brightness: u8` | How bright it is, from 76 to 255. |
| `only_background: bool` | Whether it only lights the walls and the floor, and not the furni and the users. |
| `keeps_furni_lights: bool` | Whether the furni that shine go on shining. |

| Method | What it does | Permission |
|---|---|---|
| `apply()` | Lights the room with it and keeps it in its place. The dimmer has to be on. | [furni](permissions.md#furni) |

## Myself

What the client knows about you.

| Field | What it is |
|---|---|
| `id: i32` | The number of your account. |
| `name: String` | Your name. |
| `motto: String` | Your motto. |
| `look: Look` | How you look. |
| `club: Club` | The club you belong to. |
| `respects_left: u32` | The respects you can still give today. |
| `pet_respects_left: u32` | The scratches you can still give to pets today. |
| `rights: RoomRights` | What you may do in this room. |
| `home_room: Option<i32>` | The number of the room you have as home. |
| `room: Option<i32>` | The number of the room where you are. |

## Named

Something with a name, which a menu can show: `ui.pick`.

| Method | What it does |
|---|---|
| `name() -> Cow<'_, str>` | How it reads in a menu. |

## NotificationPicture

The picture of a notification.

| One of | What it is |
|---|---|
| `Image(Image)` | A picture of the plugin: `NotificationPicture::Image(image!("bell.png"))`. |
| `Face(Look)` | The face of an avatar: `NotificationPicture::Face(user.look)`. |
| `Badge(String)` | A badge, by its code. |

## Offer

Something the shop sells.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `page: i32` | The number of its page. |
| `name: String` | Its name, in the language of the hotel. |
| `class: Option<String>` | The class of the furni it has, when it is a furni. |
| `count: i32` | How many come together. |
| `price: Vec<Price>` | What it costs. It can cost several currencies at the same time. |
| `is_only_for_the_club: bool` | Whether only the members of the club can buy it. |
| `can_be_a_gift: bool` | Whether it can be sent to somebody else. |
| `left: Option<i32>` | How many are left, when there are few. |

| Method | What it does | Permission |
|---|---|---|
| `open()` | Opens the shop on it. |  |
| `ask_to_buy()` | Opens the window of the client that asks whether to buy it. Only the player can accept it. | [shop](permissions.md#shop) |

## OwnEffect

An effect of yours.

| Field | What it is |
|---|---|
| `effect: Effect` | Which one it is. |
| `amount: u32` | How many you have. |
| `seconds_left: Option<u32>` | The seconds left of the one that is open. It is none when it never ends. |
| `is_on: bool` | Whether you have it on. |

## OwnedBadge

A badge of yours.

| Field | What it is |
|---|---|
| `code: String` | Its code, the same in every hotel. |
| `name: String` | Its name, in the language of the hotel. |
| `description: String` | What the hotel says about it. |
| `owners: Option<i32>` | How many people have it, when the hotel says it. |
| `is_worn: bool` | Whether it is one of those you are wearing. |

## OwnedBot

A bot of the inventory.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | The name it has now. |
| `motto: String` | Its motto. |
| `figure: String` | The code of the parts and colours it wears. |

| Method | What it does | Permission |
|---|---|---|
| `place_at(tile: impl Into<Tile>)` | Puts it on a tile of the room. | [use_inventory](permissions.md#use_inventory) |

## OwnedFurni

A furni of the inventory, as it was when you asked.

| Field | What it is |
|---|---|
| `id: i32` | Its number, different for each one. |
| `class: FurniClass` | What it is. |
| `can_be_traded: bool` | Whether it can be given in a trade. |
| `can_be_sold: bool` | Whether it can be sold in the marketplace. |
| `can_be_recycled: bool` | Whether the recycler takes it. |
| `expires_in: Option<Duration>` | The time it has left, when it is rented. |

| Method | What it does | Permission |
|---|---|---|
| `place()` | Takes it with the pointer, to choose where it goes. | [use_inventory](permissions.md#use_inventory) |
| `place_at(tile: impl Into<Tile>)` | Puts it on a tile of the room. It is only for furni of the floor. | [use_inventory](permissions.md#use_inventory) |
| `offer()` | Adds it to the open trade. | [trade](permissions.md#trade) |

## OwnedKind

A kind of furni of the inventory, with how many you have.

| Field | What it is |
|---|---|
| `class: FurniClass` | What it is. |
| `count: u32` | How many of them you have. |

## OwnedPet

A pet of the inventory.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | The name its owner gave it. |
| `level: i32` | Its level. |
| `kind: String` | What animal it is, as the hotel calls it. |

| Method | What it does | Permission |
|---|---|---|
| `place_at(tile: impl Into<Tile>)` | Puts it on a tile of the room. | [use_inventory](permissions.md#use_inventory) |

## Paint

How something is seen, only by you: `Paint::new().tint(Color::RED).opacity(50)`. What is not said stays as it was.

| Method | What it does |
|---|---|
| `Paint::new() -> Self` | Nothing painted yet. |
| `hide() -> Self` | Not seen, and clicks go through it. |
| `show() -> Self` | Seen, even when another paint of the plugin hides it. |
| `opacity(percent: u8) -> Self` | How solid it is, from 0 (it cannot be seen) to 100. |
| `tint(color: Color) -> Self` | Seen as through a glass of this colour. |
| `outline(color: Color) -> Self` | With a line of this colour around it. |
| `effect(effect: &Effect) -> Self` | With this effect. Only for users and bots. |
| `no_effect() -> Self` | Without any effect. Only for users and bots. |
| `hand_item(item: &HandItem) -> Self` | With this in its hand. Only for users and bots. |
| `click_through() -> Self` | Clicks go through it, to what is behind. |
| `clickable() -> Self` | Clicks stop at it, also when another paint or the player lets them go through. |
| `over(last: Self) -> Self` | This paint with another one over it. |

## Painted

What can be seen in another way, only by you, until the plugin stops. The last paint wins, so `Things::Users.hide()` and then `user.show()` leaves only that user.

| Method | What it does |
|---|---|
| `things() -> Things` | What it is, to paint it later. |
| `paint(paint: &Paint)` | Paints it. What the paint does not say stays as it was. |
| `clean()` | Takes away what the plugin painted on it. One user or one furni is then as usual, even when it was painted with others: after `Things::Users.hide()`, `user.clean()` shows that user. |
| `hide()` | Hides it. The clicks go through. |
| `show()` | Shows it again. |
| `tint(color: Color)` | Seen as through a glass of this colour. |
| `outline(color: Color)` | Draws a line of this colour around it. |
| `opacity(percent: u8)` | Makes it transparent, from 0 (it cannot be seen) to 100. |
| `click_through()` | Lets the clicks go through it, to what is behind: `Things::Me.click_through()`. |
| `clickable()` | Makes the clicks stop at it, also when the player has chosen to click through the avatars. |
| `pretend(guise: Guise)` | Shows it as something it is not, until `clean`. Only you see it, and where it is and what it does are the same. |
| `pretend_direction(direction: Direction)` | Shows it looking to another side: `Things::Users.pretend_direction(Direction::South)`. Not for pets nor what is on a wall. |
| `pretend_dance(dance: Dance)` | Shows it dancing: `Things::Friends.pretend_dance(Dance::Rollie)`. Not for pets nor furni. |
| `pretend_state(state: i32)` | Shows a furni in another state, such as on or open: `furni.pretend_state(1)`. Only for furni. |
| `pretend_effect(effect: &Effect)` | Shows an effect on it, whether you have it or not: `Things::Me.pretend_effect(&effect)`. Not for pets nor furni. |
| `pretend_hand_item(item: &HandItem)` | Shows something in its hand: `Things::Me.pretend_hand_item(&item)`. Not for pets nor furni. |

## PastLine

A line of the chat history.

| Field | What it is |
|---|---|
| `name: String` | The name of who said it. |
| `text: String` | What was said. |
| `voice: Option<Voice>` | How it was said. It is none for the notices. |
| `bubble: Bubble` | The bubble it had. |
| `time: String` | The time of the day, like `18:05:33`. |

## Pet

A pet of the room, as it was when you asked.

It also has the methods of [InRoom](things.md#inroom) and [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `index: i32` | Its place in the room, which changes every time it enters. |
| `id: i32` | Its number. |
| `name: String` | Its name. |
| `owner: String` | The name of its owner. |
| `level: i32` | Its level. |

| Method | What it does | Permission |
|---|---|---|
| `ask_care()` | Asks how it is. It arrives at the event `pet_care`. |  |
| `scratch()` | Scratches it. You can only do it some times each day. | [interact](permissions.md#interact) |
| `ask_orders()` | Asks which orders it knows. They arrive at the event `pet_orders`. |  |
| `order(order: PetOrder)` | Tells it to do something, which everybody reads in the chat. | [speak](permissions.md#speak) |

## Photo

The photo a furni of the wall shows.

| Field | What it is |
|---|---|
| `author: String` | The name of who took it. |
| `author_id: i32` | The number of the account of who took it. |
| `taken: Option<Date>` | When it was taken. |
| `text: String` | What was written under it. |
| `address: Option<String>` | The address of the picture: `Web.open(…)` shows it in the browser. |

## Price

An amount of one currency.

| Field | What it is |
|---|---|
| `amount: i32` | How much. |
| `currency: Currency` | Of which currency. |

## Quest

A quest and how far you are.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name, in the language of the hotel. |
| `campaign: String` | The code of the campaign it belongs to. |
| `done: i32` | What you have done. |
| `needed: i32` | What it needs. |
| `is_accepted: bool` | Whether it is the one you are doing. |
| `reward: Option<Price>` | What it gives. |
| `time_left: Option<Duration>` | The time it has left, when it has an end. |

## RewardTrack

A track of prizes and how far you are.

| Field | What it is |
|---|---|
| `code: String` | Its code, the same in every hotel. |
| `points: i32` | The points you have. |
| `needed: i32` | The points of its last prize. |
| `is_premium: bool` | Whether you have its premium part. |
| `prizes_ready: u32` | The prizes you can already take. |

## RightsHolder

Somebody with rights in your room.

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |

| Method | What it does | Permission |
|---|---|---|
| `take_rights()` | Takes the rights away from them. | [moderate](permissions.md#moderate) |

## RoomInfo

The room where you are, as it was when you asked.

| Field | What it is |
|---|---|
| `id: i32` | The number of the room: `Room.go(id)` takes you to it. |
| `name: String` | Its name. Empty while the hotel has not told it yet. |
| `owner: String` | The name of its owner. |
| `description: String` | What its owner wrote about it. |
| `most_users: i32` | How many people fit in it. |
| `score: i32` | The likes it has. |
| `tags: Vec<String>` | Its tags. |
| `rights: RoomRights` | What you can do in it. |
| `width: i32` | How many tiles it measures from left to right. |
| `length: i32` | How many tiles it measures from back to front. |
| `door: Option<Tile>` | The tile of the door, when it has one. |

| Method | What it does |
|---|---|
| `can_build() -> bool` | Whether you can move the furni of others. |
| `is_mine() -> bool` | Whether the room is yours. |

## RoomSettings

The settings of a room of yours. Change its fields and `settings.save()`.

| Field | What it is |
|---|---|
| `room: i32` | The number of the room. |
| `name: String` | Its name. |
| `description: String` | What it says about itself. |
| `tags: Vec<String>` | Its tags, two at most. |
| `door: Door` | Who may enter. |
| `password: Option<String>` | A new password, for `Door::Password`. The one it has is never told. |
| `most_users: i32` | How many people fit. The hotel only takes some numbers: the nearest one is used. |
| `trading: Trading` | Who may trade. |
| `allows_pets: bool` | Whether others may bring their pets. |
| `allows_pets_to_eat: bool` | Whether the pets of others may eat the food of the room. |
| `mutes_pets: bool` | Whether the pets are quiet. |
| `allows_walking_through: bool` | Whether a user can go through another one. |
| `hides_walls: bool` | Whether the walls are hidden. |
| `who_can_mute: WhoCan` | Who may mute users. |
| `who_can_kick: WhoCan` | Who may kick users out. |
| `who_can_ban: WhoCan` | Who may ban users. |

| Method | What it does | Permission |
|---|---|---|
| `save()` | Saves them in the room, as the button of its window does. | [room_settings](permissions.md#room_settings) |

## Sale

Something you sell in the marketplace.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name, in the language of the hotel. |
| `class: String` | The name of its kind, the same in every hotel. |
| `price: i32` | What it costs, in credits. |
| `state: SaleState` | What has happened to it. |
| `time_left: Duration` | The time it will be there. |

## ShopPage

A page of the shop.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | What the shop shows in its menu. |
| `parent: Option<i32>` | The number of the page that has it inside. |
| `offers: u32` | How many offers the hotel says it has. |

| Method | What it does | Permission |
|---|---|---|
| `open()` | Opens the shop on it. |  |
| `ask_offers()` | Asks for what it sells. It arrives in the event `shop_offers`. | [shop](permissions.md#shop) |

## ShownGroup

The group an avatar shows.

| Field | What it is |
|---|---|
| `id: i32` | The number of the group. |
| `name: String` | Its name. |

## SnowWarMatch

How a SnowWar match goes.

| Field | What it is |
|---|---|
| `stage: SnowWarStage` | The part of the match. |
| `in_arena: bool` | Whether you are in the arena. |

## Song

A song.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name. |
| `author: String` | Who made it. |

## Spot

Where an avatar is and where it looks.

| Field | What it is |
|---|---|
| `tile: Tile` | The tile where it is. |
| `height: f32` | How high it is, in tiles. |
| `direction: Direction` | Where its body looks. |
| `pose: Pose` | What it is doing. |

## Target

What is under the pointer.

| One of | What it is |
|---|---|
| `Nothing` | Nothing: the background. |
| `Tile(Tile)` | A tile of the floor. |
| `Wall` | A wall of the room. |
| `User(User)` | A user. |
| `Bot(Bot)` | A bot. |
| `Pet(Pet)` | A pet. |
| `Furni(Furni)` | A furni, on the floor or on a wall. |
| `Window` | A window, a menu or a bar. |

| Method | What it does |
|---|---|
| `user() -> Option<&User>` | The user, when it is one. |
| `furni() -> Option<&Furni>` | The furni, when it is one. |

## Things

Which things of the room. What enters later and fits is one of them too.

It also has the methods of [Painted](things.md#painted).

| One of | What it is |
|---|---|
| `Me` | Your avatar. |
| `Users` | Every user but you. |
| `Friends` | Your friends. |
| `Bots` | Every bot. |
| `Pets` | Every pet. |
| `Furni` | Every furni, on the floor and on the walls. |
| `Named(String)` | The users, bots and pets with this name, in capitals or not. |
| `Wearing(Look)` | The users who are dressed like this, but you. |
| `PointsUpTo(i32)` | The users with this activity points or less, but you. |
| `Adverts` | The billboards with adverts of the public rooms. |
| `OwnedBy(String)` | The furni of this owner. |
| `Class(String)` | The furni with this code: `class.things()` writes it for you. |
| `OneFurni(FurniId)` | One furni: `furni.things()` writes it for you. |
| `One(i32)` | One user, bot or pet by its place in the room: `user.things()` writes it for you. |

## Tile

A tile of the room. Where one is asked for, its two numbers do too: `Me.walk((4, 7))`.

| Field | What it is |
|---|---|
| `x: i32` | It grows to the right and front of the screen. |
| `y: i32` | It grows to the left and front of the screen. |

| Method | What it does | Permission |
|---|---|---|
| `click()` | Clicks it, like you would. | [click](permissions.md#click) |
| `walk_to()` | Walks to it. | [walk](permissions.md#walk) |
| `distance_to(other: impl Into<Self>) -> i32` | How many steps there are to another tile, when nothing is in the way. |  |

## Timer

Something that is going to run, and can be stopped or paused. As a field of the plugin, with `#[skip]`, it is stopped at first. Written as a text it is the time it has left, such as `4:59`. It also stops when it is dropped.

| Method | What it does |
|---|---|
| `after(wait: Duration, run: impl FnOnce(&mut P))` | Runs something once, after some time. What it was doing before stops. `self.timer.after(Duration::from_secs(60), Self::ring);` or, for more than one thing, `\|plugin\| { … }` in its place. |
| `every(period: Duration, run: impl Fn(&mut P))` | Runs something again and again. What it was doing before stops. To speak, walk, use furni or do anything else in the name of the player each time, use `automate`. `self.timer.every(Duration::from_secs(1), Self::look);` or, for more than one thing, `\|plugin\| { … }` in its place. |
| `automate(period: Duration, run: impl Fn(&mut P))` | Runs something again and again, as `every`, and lets it do things in the name of the player each time. What it was doing before stops. `self.timer.automate(Duration::from_secs(5), \|_: &mut Self\| Chat.say("Welcome"));` |
| `stop()` | It does not run any more. |
| `pause()` | Stops the time, until `go_on`. |
| `go_on()` | Goes on from where `pause` left it. |
| `is_running() -> bool` | Whether its time passes: it has begun, and is neither paused nor over. |
| `is_stopped() -> bool` | Whether there is nothing to wait for: it has not begun, it was stopped or it is over. A paused one is not stopped. |
| `left() -> Duration` | The time until it runs, or nothing when it is stopped. A window or an overlay that shows it is drawn again every second. |
| `progress() -> f32` | How much of its time has passed, from `0.0` to `1.0`: `ui.progress("", self.timer.progress());`. |

## TradeSide

What one of the two offers.

| Field | What it is |
|---|---|
| `name: String` | The name of who offers it. |
| `furni: Vec<TradedFurni>` | The furni that are offered. |
| `credits: i32` | The credits its furni are worth, as the hotel says it. |
| `has_accepted: bool` | Whether they accept the trade as it is now. |

| Method | What it does |
|---|---|
| `count(kind: &str) -> usize` | How many furni of a kind it has, by its class or its name. |

## TradeState

The trade that is open.

| Field | What it is |
|---|---|
| `mine: TradeSide` | What you offer. |
| `theirs: TradeSide` | What the other one offers. |
| `is_confirming: bool` | Both have accepted, and it only has to be confirmed. |

## TradedFurni

Something that somebody offers in a trade.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `class: FurniClass` | What it is. |

## User

A user of the room, as they were when you asked.

It also has the methods of [InRoom](things.md#inroom) and [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `index: i32` | Their place in the room, which changes every time they enter. |
| `id: i32` | The number of their account. |
| `name: String` | Their name. |
| `motto: String` | Their motto. |
| `look: Look` | How they look. |
| `group: Option<ShownGroup>` | The group they show. |
| `achievement_points: u32` | The points of their achievements. |
| `is_me: bool` | Whether it is you. |
| `is_friend: bool` | Whether they are a friend of yours. |
| `relationship: Option<Relationship>` | What they are to you, when you have said it. |
| `is_ignored: bool` | Whether you ignore them. |
| `is_staff: bool` | Whether they are of the staff of the hotel. |
| `dance: Dance` | The dance they are dancing, or `Dance::Stop`. |
| `is_typing: bool` | Whether they are writing. |
| `is_away: bool` | Whether they have been still for so long that they fell asleep. |
| `hand_item: Option<HandItem>` | What they hold in the hand. |
| `effect: Option<Effect>` | The effect they have on. |

| Method | What it does | Permission |
|---|---|---|
| `whisper(text: impl ToString)` | Whispers to them. | [speak](permissions.md#speak) |
| `respect()` | Gives them one of your respects of today. | [interact](permissions.md#interact) |
| `trade()` | Asks them to trade. | [interact](permissions.md#interact) |
| `ask_as_friend()` | Asks them to be your friend. | [interact](permissions.md#interact) |
| `set_relationship(relationship: Option<Relationship>)` | Says what they are to you, when they are your friend. `None` forgets it. | [friends](permissions.md#friends) |
| `ignore()` | Stops seeing what they say. | [interact](permissions.md#interact) |
| `stop_ignoring()` | Sees again what they say. | [interact](permissions.md#interact) |
| `open_profile()` | Opens their profile. |  |
| `ask_profile()` | Asks the hotel for their profile. It arrives later at the event `profile`. | [users](permissions.md#users) |
| `ask_badges()` | Asks the hotel for the badges they wear. They arrive later at the event `badges`. | [users](permissions.md#users) |
| `copy_look()` | Dresses you like them. | [look](permissions.md#look) |
| `kick()` | Kicks them out of the room, where you may. | [moderate](permissions.md#moderate) |
| `mute(minutes: u32)` | Mutes them for some minutes, where you may. | [moderate](permissions.md#moderate) |
| `ban(time: BanTime)` | Bans them from the room, where you may. | [moderate](permissions.md#moderate) |
| `give_rights()` | Gives them rights in your room. | [moderate](permissions.md#moderate) |
| `take_rights()` | Takes their rights in your room away. | [moderate](permissions.md#moderate) |
| `wired_values() -> Vec<WiredValue>` | The values of the wired they have, among those the client knows. |  |
| `ask_wired_values()` | Asks the hotel for the values of the wired they have. They arrive at the event `wired_values`. |  |
| `set_wired_value(variable: impl ToString, value: i32)` | Changes one of the values of the wired it has: `Wired.set_value` tells more. | [wired](permissions.md#wired) |

## WiredOwner

Whose value it is.

| One of | What it is |
|---|---|
| `Room` | The room. |
| `User(i32)` | A user, by their place in the room: `user.index`. |
| `Furni(FurniId)` | A furni. |

## WiredValue

What a variable of the wired is worth for the room, a user or a furni.

| Field | What it is |
|---|---|
| `name: String` | The name of the variable. It is empty until the client knows the variables: `Wired.ask_variables()`. |
| `value: i64` | Its number, or 0 when the variable is only there or not. |
| `text: Option<String>` | The text the room gives to that number, when it has one. |

## WiredVariable

A variable of the wired of the room.

| Field | What it is |
|---|---|
| `name: String` | Its name. |
| `holder: Holder` | What has it. |
| `has_value: bool` | Whether it has a number, or is only there or not. |
