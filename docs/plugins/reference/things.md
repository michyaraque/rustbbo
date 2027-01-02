# The things of the client

This page is written from the code. Do not change it by hand.

What the calls and the events give you, with its fields and what can be done with it. A thing is a picture of the moment when you asked: it does not change on its own.

[Achievement](#achievement) · [AddedTab](#addedtab) · [AiModel](#aimodel) · [AiProgress](#aiprogress) · [Atmosphere](#atmosphere) · [BannedUser](#banneduser) · [BarPlan](#barplan) · [BarTab](#bartab) · [Body](#body) · [Bot](#bot) · [Carried](#carried) · [CarriedSpot](#carriedspot) · [Collectible](#collectible) · [Collection](#collection) · [CollectorScore](#collectorscore) · [Color](#color) · [CommandInfo](#commandinfo) · [DailyTask](#dailytask) · [Date](#date) · [Day](#day) · [Drawn](#drawn) · [Effect](#effect) · [Figure](#figure) · [FloorPlan](#floorplan) · [FoundList](#foundlist) · [FoundRoom](#foundroom) · [Friend](#friend) · [FriendRequest](#friendrequest) · [Furni](#furni) · [FurniClass](#furniclass) · [FurniDetails](#furnidetails) · [FurniId](#furniid) · [FurniLook](#furnilook) · [FurniShape](#furnishape) · [FurniSpot](#furnispot) · [FurniValue](#furnivalue) · [Garment](#garment) · [GarmentChoice](#garmentchoice) · [GarmentColor](#garmentcolor) · [Ghost](#ghost) · [GhostId](#ghostid) · [GroupEntry](#groupentry) · [Guise](#guise) · [HandItem](#handitem) · [Held](#held) · [Icon](#icon) · [InRoom](#inroom) · [Index](#index) · [Light](#light) · [LightId](#lightid) · [Look](#look) · [MarketDay](#marketday) · [MarketOffer](#marketoffer) · [MarketSearch](#marketsearch) · [Method](#method) · [Mood](#mood) · [Myself](#myself) · [Named](#named) · [NotificationPicture](#notificationpicture) · [Offer](#offer) · [OwnEffect](#owneffect) · [OwnTab](#owntab) · [OwnedBadge](#ownedbadge) · [OwnedBot](#ownedbot) · [OwnedFurni](#ownedfurni) · [OwnedKind](#ownedkind) · [OwnedPet](#ownedpet) · [Paint](#paint) · [Painted](#painted) · [PastLine](#pastline) · [Pet](#pet) · [Photo](#photo) · [PlacedTab](#placedtab) · [PluginAction](#pluginaction) · [PluginAnswer](#pluginanswer) · [PluginOffer](#pluginoffer) · [PluginParameter](#pluginparameter) · [PluginPlace](#pluginplace) · [PluginSearch](#pluginsearch) · [Point](#point) · [Price](#price) · [Print](#print) · [Quest](#quest) · [Request](#request) · [RewardTrack](#rewardtrack) · [RightsHolder](#rightsholder) · [RoomInfo](#roominfo) · [RoomSettings](#roomsettings) · [Sale](#sale) · [Scrollbar](#scrollbar) · [Shape](#shape) · [ShopPage](#shoppage) · [ShownGroup](#showngroup) · [Side](#side) · [Sight](#sight) · [Sketch](#sketch) · [Slot](#slot) · [SlotTouch](#slottouch) · [SnowWarMatch](#snowwarmatch) · [Song](#song) · [Spot](#spot) · [Style](#style) · [TabPaint](#tabpaint) · [Talk](#talk) · [Target](#target) · [Things](#things) · [Tile](#tile) · [Timer](#timer) · [ToolGroup](#toolgroup) · [ToolInput](#toolinput) · [TradeSide](#tradeside) · [TradeState](#tradestate) · [TradedFurni](#tradedfurni) · [TraxPack](#traxpack) · [TraxState](#traxstate) · [User](#user) · [WallSpot](#wallspot) · [Whole](#whole) · [WiredAnswer](#wiredanswer) · [WiredBox](#wiredbox) · [WiredChange](#wiredchange) · [WiredField](#wiredfield) · [WiredFieldValue](#wiredfieldvalue) · [WiredOwner](#wiredowner) · [WiredValue](#wiredvalue) · [WiredVariable](#wiredvariable)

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

## AddedTab

A tab of yours, just added.

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | Paints it with a colour. |
| `frame(color: Color) -> Self` | Puts a frame of a colour round it. The tabs together with the same one share it. |
| `icon(icon: impl Into<Option<Icon>>) -> Self` | Its icon: an image of yours, a furni or a badge, such as `.icon(image!("star.png"))`, or what the player chose with `ui.icon`. There is room for 32 by 32, and what is larger is seen at half its size. |
| `number(number: u32) -> Self` | A number at its end. A tab that holds friends says by itself how many of them are online. |
| `tip(tip: impl ToString) -> Self` | What is read with the pointer over it, instead of its name. |
| `holding(friends: &[i32]) -> Self` | The friends it holds, by their account numbers: they leave the bar, unless you place them too, and their news are seen on it. |
| `holding_the_rest() -> Self` | It holds the friends that you place nowhere else and that no other tab holds. |
| `open(is_open: bool) -> Self` | While it is open, the friends it holds are beside it, all inside one frame. A click does not open it alone: turn a field of yours in `friend_bar_clicked` and give it here. |

## AiModel

A model of a service the player has connected.

| Field | What it is |
|---|---|
| `name: String` | Its name, as `Talk::model` takes it. |
| `service: String` | The name of its service, such as `Anthropic`. |

## AiProgress

What a talk with the AI is doing.

| Field | What it is |
|---|---|
| `step: u32` | Which step it is on, from 1. Each time it uses tools and reads their answers is one. |
| `note: String` | What it said before its last tools, which is what it is about to do. |
| `tool: String` | The tool that is running, or how far it has got. It is empty while the AI thinks. |
| `tokens: u32` | The tokens it has used for this question, without those that were reused. |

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

## BarPlan

The friend bar while you arrange it: what comes first is more to the left.

| Method | What it does |
|---|---|
| `friend(id: i32) -> PlacedTab` | The tab of a friend, by their account number. It is only there while they are online. |
| `rest() -> PlacedTab` | The friends that you place nowhere else and that no tab of yours holds. Without it, they go at the end. |
| `tab(id: u32, name: impl ToString) -> AddedTab` | A tab of yours with a name, about 10 letters. A click on it arrives at the event `friend_bar_clicked` with this number, and each tab has its own: a second one with the same is left out. |

## BarTab

A tab of the friend bar, in its place.

| One of | What it is |
|---|---|
| `Friend{ id: i32, paint: TabPaint }` | A friend, while they are online. |
| `Rest{ paint: TabPaint }` | The friends that are nowhere else, one after another. |
| `Own{ tab: OwnTab, paint: TabPaint }` | One of the plugin. |

## Body

What a request sends.

| One of | What it is |
|---|---|
| `Json(String)` | A text of JSON, sent as `application/json`. |
| `Text(String)` | A plain text, sent as `text/plain`. |

## Bot

A bot of the room, as it was when you asked.

It also has the methods of [InRoom](things.md#inroom) and [Painted](things.md#painted).

| Field | What it is |
|---|---|
| `index: i32` | Its place in the room, which changes every time it enters. |
| `id: i32` | Its number. |
| `name: String` | Its name. |
| `motto: String` | Its motto. |

## Carried

What goes with the pointer until the player says where to put it: in the room, or on a slot of `ui.slot`.

| One of | What it is |
|---|---|
| `Furni(FurniClass)` | A furni of the inventory. |
| `Lent{ class: FurniClass, color: Option<Color> }` | A furni lent by the Builders Club, with the colour the player has chosen when it is one that has several. |
| `Bot(i32)` | A bot of the inventory, by its number. |
| `Pet(i32)` | A pet of the inventory, by its number. |

| Method | What it does |
|---|---|
| `class() -> Option<&FurniClass>` | What it is, when it is a furni. |

## CarriedSpot

Where a furni that goes with the pointer would be left.

| Field | What it is |
|---|---|
| `class: FurniClass` | What it is. |
| `tile: Tile` | The tile under the pointer. |
| `direction: Direction` | Where it looks. |
| `height: f32` | How high it is shown, in tiles. |
| `fits: bool` | Whether the hotel lets it be there. |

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

## Drawn

Something that has just been drawn in a canvas: how it looks and which one it is.

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | With this colour. A picture is seen as through a glass of it. |
| `border(color: Color) -> Self` | With a line of this colour around it, for a rectangle, a circle or a polygon. |
| `opacity(percent: u8) -> Self` | How much it covers what is behind, from 0 to 100. |
| `width(pixels: u32) -> Self` | So many pixels thick, for a line. |
| `curved() -> Self` | Goes through the points of a path as a curve. When they go to the right it is never higher nor lower than they are, so a chart says nothing that is not true. |
| `fill_to(y: i32) -> Self` | Fills what is between a path that goes to the right and this height, with its colour, which fades away towards there. |
| `round(pixels: u32) -> Self` | With its corners round, so many pixels, for a rectangle. |
| `smooth() -> Self` | With soft edges, for a line, a circle or a polygon. Without it they are made of whole pixels, as everything in the game. |
| `glide() -> Self` | When it changes place it goes there little by little, moved by the client, instead of jumping. It needs a number, which says that it is the same one as before. |
| `size(pixels: u32) -> Self` | With letters of this size, for a text. They are of 12 when nothing is said. |
| `bold() -> Self` | In bold, for a text. |
| `centred() -> Self` | With its middle in the point, and not its corner, for a text. |
| `part(from: impl Into<Point>, (width, height): (u32, u32)) -> Self` | Only a part of it, for a picture that has several in one: where the part begins in the picture and its size. Its corner is then in the point: `draw.image(image!("icons.png"), (40, 25)).part((16, 0), (16, 16))`. It works with those of `image` and `client_image`. |
| `facing(to: Direction) -> Self` | Where an avatar looks. |
| `id(number: u32) -> Self` | Gives it a number, to know that it is this one that is touched. Several with the same number are one thing. |
| `draggable() -> Self` | Lets the player drag it, with everything that has its number. The client moves it while it is dragged, and `touch.dropped()` says where it was left: it goes back if the plugin does not draw it there. |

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

## Figure

One thing of a canvas: what it is, where it is and how it looks.

| Field | What it is |
|---|---|
| `at: Point` | Where it is. |
| `shape: Shape` | What it is. |
| `color: Option<Color>` | Its colour, when it was said. |
| `border: Option<Color>` | The colour of the line around it. |
| `opacity: u8` | How much it covers what is behind, from 0 to 100. |
| `id: Option<u32>` | Its number, to know that it is this one that is touched. |
| `is_draggable: bool` | Whether the player can drag it. |
| `is_smooth: bool` | Whether its edges are soft. |
| `glides: bool` | Whether it goes little by little to its place when that changes. |

## FloorPlan

The floor that is being drawn in the editor of the floor. Nothing of it is in the room until the player saves it.

| Constant | What it is |
|---|---|
| `FloorPlan::HIGHEST` | The highest a tile can be. |

| Field | What it is |
|---|---|
| `rows: Vec<Vec<Option<u8>>>` | The height of each tile, row by row from the back, or nothing where there is no floor. |
| `door: Option<Tile>` | The tile of the door. |
| `door_direction: Direction` | Where those who come in look. |

| Method | What it does |
|---|---|
| `FloorPlan::color(height: u8) -> Color` | The colour the editor of the client gives to a tile of this height. |
| `FloorPlan::color_when_taken(height: u8) -> Color` | The colour the editor of the client gives to a tile of this height when it has furni on it. |
| `width() -> i32` | How many tiles it measures from left to right. |
| `length() -> i32` | How many tiles it measures from back to front. |
| `height(tile: impl Into<Tile>) -> Option<u8>` | The height of a tile, or nothing where there is no floor. |
| `set_height(tile: impl Into<Tile>, height: impl Into<Option<u8>>)` | Changes the height of a tile, or takes the floor away from it with `None`. The plan grows when the tile is out of it, up to 64 on each side. |
| `tiles() -> impl Iterator<Item = Tile>` | The tiles that have floor. |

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
| `state: i32` | The number of what it draws: off or on, the side of a dice, how a water joins the ones around it… The state that the wired read and change can be another number: `furni.wired_value("@state")`. |

| Method | What it does | Permission |
|---|---|---|
| `wired_values() -> Vec<WiredValue>` | The values of the wired it has, among those the client knows. |  |
| `wired_value(name: &str) -> Option<i64>` | What one variable of the wired is worth for it, by its name, when the client knows it: `@state` is the state that the wired read and change, which is not always `furni.state`, the number of what it draws. |  |
| `ask_wired_values()` | Asks the hotel for the values of the wired it has. They arrive at the event `wired_values`. |  |
| `set_wired_value(variable: impl ToString, value: i32)` | Changes one of the values of the wired it has: `Wired.set_value` tells more. | [wired](permissions.md#wired) |
| `photo() -> Option<Photo>` | The photo it shows. Nothing when it is not one, or when only the hotel knows what it has. |  |
| `use_it()` | Uses it, like a double click: turns on a lamp, throws a dice, opens its window… | [furni](permissions.md#furni) |
| `click()` | Clicks it once. | [click](permissions.md#click) |
| `walk_to()` | Walks to its tile. It does nothing with a furni of the wall. | [walk](permissions.md#walk) |
| `spot() -> Option<FurniSpot>` | Where it is, on the floor or on a wall. |  |
| `move_to(spot: impl Into<FurniSpot>)` | Moves it, when you have rights: one of the floor to a tile, `furni.move_to((4, 7))`, and one of the wall to a `WallSpot`. It does nothing with a place of the other kind. | [furni](permissions.md#furni) |
| `turn()` | Turns it to the next direction, when you have rights. | [furni](permissions.md#furni) |
| `palette() -> Vec<Color>` | The colours it can be painted with. It is empty when it cannot change its colour. |  |
| `color() -> Option<Color>` | The colour it is painted with, when it is one that can change it. |  |
| `recolor(color: Color)` | Paints it with a colour of its palette, when you have rights. It does nothing with any other colour. | [furni](permissions.md#furni) |
| `recolor_alike(alike: Alike, color: Color)` | Paints together all the furni of the room that are like it, also those placed for something else: to paint only some of them, use `recolor` with each one. | [furni](permissions.md#furni) |
| `set_stack_height(height: f32)` | Gives it its height, from 0 to 80, when it is a stacking or walking tile and you may. What is left on it stays at that height. | [furni](permissions.md#furni) |
| `is_lent() -> bool` | Whether it is of the Builders Club. |  |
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
| `FurniClass::search(words: impl ToString) -> Vec<Self>` | The ones whose name has these words, or whose code begins so, 100 at most. |
| `is_called(name: &str) -> bool` | Whether this is its name or its code, in capitals or not. |
| `in_room() -> Vec<Furni>` | The furni of this kind that are in the room. |
| `shape() -> Option<FurniShape>` | How high it is and where it can look. Nothing when it is not a kind of the hotel. |
| `details() -> Option<FurniDetails>` | Its description, its line, its category and the garments it gives. Nothing when it is not a kind of the hotel. For many, `Furniture.details(…)` asks for all of them at once. |
| `states() -> Vec<i32>` | The states it has pictures for, from the first to the last. It is empty until the client has its pictures. |
| `show_ghost(tile: impl Into<Tile>, direction: Direction, state: i32)` | Shows one in the room that only you see and nobody can touch. It goes away with `remove_ghosts`, when you leave the room or when the plugin stops. One of the wall hangs on the wall behind the tile: on the left one when it looks to the `East`, and on the right one to the `South`. `ghost` also chooses its height and how it is seen. |
| `ghost(tile: impl Into<Tile>) -> Ghost` | Begins one that only you see: `class.ghost(tile).height(1.5).opacity(50).outline(Color::GREEN).show()`. |

## FurniDetails

What the hotel says of a class of furni, apart from what every `FurniClass` has.

| Field | What it is |
|---|---|
| `description: String` | Its description in this hotel. It is empty in the hotels that do not show them. |
| `line: String` | The line of furni it belongs to, or nothing. |
| `category: String` | The category the hotel gives it, such as `chair` or `lighting`. It is the same in every hotel. |
| `garments: Vec<u32>` | The numbers of the garments it gives, of any part and gender. Only those of `FurniKind::Clothing` have them. |

## FurniId

What tells a furni from the others of the room.

| Field | What it is |
|---|---|
| `number: i32` | Its number. |
| `on_wall: bool` | Whether it hangs on a wall. A furni of the floor can have the same number. |

## FurniLook

How one of a kind of furni looks. What is `None` stays as it comes.

| Field | What it is |
|---|---|
| `direction: Option<Direction>` | Where it looks, when it is one of the directions it has. |
| `state: Option<i32>` | Its state. |
| `color: Option<Color>` | Its colour, when it is a block of the Builders Club and this is one of its palette. |

## FurniShape

How a kind of furni is.

| Field | What it is |
|---|---|
| `height: f32` | How much it raises what is put on it, in tiles. |
| `directions: Vec<Direction>` | Where it can look, in the order in which it turns. It is empty until the client has its pictures, which it has when there is one in the room. |

## FurniSpot

Where a furni is, on the floor or on a wall: `furni.spot()` says it, and `furni.move_to(spot)` takes it.

| One of | What it is |
|---|---|
| `Floor(Tile)` | On this tile of the floor. |
| `Wall(WallSpot)` | On a wall. |

| Method | What it does |
|---|---|
| `tile() -> Tile` | Its tile: the one it is on, or the one behind its wall. |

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

## Icon

A small picture of something: an image of yours, a furni or a badge. A field with an `Option<Icon>` is saved as any other, and the player chooses it with `ui.icon("Icon", &mut self.icon, &[image!("star.png")])`.

| One of | What it is |
|---|---|
| `Image(Image)` | An image of the plugin. |
| `Furni(String)` | The icon of a furni, by its code: `Icon::furni("throne")`. |
| `Badge(String)` | A badge, by its code: `Icon::badge("ACH_Login1")`. |

| Method | What it does |
|---|---|
| `Icon::furni(code: impl ToString) -> Self` | The icon of a furni, by its code. |
| `Icon::badge(code: impl ToString) -> Self` | A badge, by its code. |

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

## Method

What a request does with the page.

| One of | What it is |
|---|---|
| `Get` | Reads it. |
| `Post` | Sends something new to it. |
| `Put` | Writes it whole. |
| `Patch` | Changes a part of it. |
| `Delete` | Deletes it. |

| Method | What it does |
|---|---|
| `sends_a_body() -> bool` | Whether it sends a body: `Post`, `Put` and `Patch` do. |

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

## OwnTab

A tab that a plugin adds to the friend bar.

| Field | What it is |
|---|---|
| `id: u32` | The number you give it, which the event says. |
| `name: String` | What is written on it. |
| `tip: String` | What is read with the pointer over it, or its name. |
| `icon: Option<Icon>` | Its picture. |
| `number: Option<u32>` | The number at its end. |
| `held: Vec<i32>` | The account numbers of the friends it holds. |
| `holds_the_rest: bool` | Whether it holds the friends that are nowhere else. |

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
| `place_looking(tile: impl Into<Tile>, direction: Direction)` | Puts it on a tile of the room, looking there. It is only for furni of the floor. | [use_inventory](permissions.md#use_inventory) |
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
| `hide_name()` | Does not write its name when the pointer is on it: `Things::Users.hide_name()`. For users, bots and pets. |
| `show_name()` | Writes its name again when the pointer is on it: `Things::Friends.show_name()` after `Things::Users.hide_name()`. |
| `hide_friend_name()` | Does not write the green name of a friend in the room: `Things::Friends.hide_friend_name()`. |
| `show_friend_name()` | Writes the green name of a friend in the room again. |
| `cursor(cursor: Cursor)` | Changes the pointer while it is on it: `Things::Pets.cursor(Cursor::Help)`. `Cursor::Usual` leaves the one of the client. |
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

## PlacedTab

The tab of a friend, or those of the rest, just placed.

| Method | What it does |
|---|---|
| `color(color: Color) -> Self` | Paints it with a colour. |
| `frame(color: Color) -> Self` | Puts a frame of a colour round it. The tabs together with the same one share it. |

## PluginAction

One thing an installed plugin can do, with its places and parameters.

| Field | What it is |
|---|---|
| `plugin: String` | The identifier of the plugin that owns it. |
| `plugin_name: String` | The name of that plugin in the language of the client. |
| `action: String` | The name of its method. |
| `help: String` | What it does, in the language of the client. |
| `places: Vec<PluginPlace>` | Its commands, menu entries, windows and panels. |
| `parameters: Vec<PluginParameter>` | What its method receives, in order. |

## PluginAnswer

What running, reading or touching something in another plugin has answered.

| One of | What it is |
|---|---|
| `Waiting(String)` | It is not finished yet, and this says what it waits for. |
| `Done(String)` | It finished, and this is what the plugin showed or notified. |
| `Wrong(String)` | It did not run or failed, and this says why. |

## PluginOffer

A plugin that is in the shop of plugins of the client.

| Field | What it is |
|---|---|
| `id: String` | Its identifier in the shop. |
| `name: String` | Its name in the language of the client. |
| `description: String` | What it does, in the language of the client. |
| `authors: Vec<String>` | Who made it. |
| `version: String` | The newest version in the shop. |
| `category: Option<String>` | Its category, when it has one. |
| `installed: bool` | Whether it is already installed in this client. |

## PluginParameter

What one control of a window or a panel is.

| Field | What it is |
|---|---|
| `name: String` | How the method of the plugin calls it. |
| `kind: String` | What it can be, such as a furni of the room or a whole number. |
| `is_optional: bool` | Whether it can be left out. |

## PluginPlace

Where an action of another plugin appears.

| Field | What it is |
|---|---|
| `kind: String` | A command, a menu, a window or a panel: `command`, `menu`, `window` or `panel`. |
| `name: String` | The command as it is written after the colon, the title of the window or the label of the menu or the panel. |
| `target: Option<String>` | What a menu or a panel belongs to, such as `furni` or `user`. |

## PluginSearch

What the other plugins of the client have for a search.

| Field | What it is |
|---|---|
| `ready: bool` | Whether the shop list has arrived. |
| `actions: Vec<PluginAction>` | What the installed plugins can do that matches the words. |
| `offers: Vec<PluginOffer>` | The plugins of the shop that match the words, with whether they are installed. |

## Point

A place in a drawing of `ui.canvas`, in pixels from its corner above on the left. `(40, 25)` is one too.

| Field | What it is |
|---|---|
| `x: i32` | It grows to the right. |
| `y: i32` | It grows down. |

## Price

An amount of one currency.

| Field | What it is |
|---|---|
| `amount: i32` | How much. |
| `currency: Currency` | Of which currency. |

## Print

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

## Request

A request to a page: `Web.request(&Request::post("https://example.com/notes").json(&note))`. The client checks it before it leaves: its host, its method and its headers are those the permission `web` of `Cargo.toml` declares.

| Field | What it is |
|---|---|
| `method: Method` | What it does. |
| `address: String` | The address. |
| `query: Vec<(String, String)>` | The names and values added to the address after `?`, escaped by the client. |
| `headers: Vec<(String, String)>` | Its own headers. |
| `body: Option<Body>` | What it sends. |
| `tag: String` | A text of yours that comes back in the answer, to tell answers apart. |

| Method | What it does |
|---|---|
| `Request::new(method: Method, address: impl ToString) -> Self` | A request that does this to an address. |
| `Request::get(address: impl ToString) -> Self` | Reads a page. |
| `Request::post(address: impl ToString) -> Self` | Sends something new to a page. |
| `Request::put(address: impl ToString) -> Self` | Writes a page whole. |
| `Request::patch(address: impl ToString) -> Self` | Changes a part of a page. |
| `Request::delete(address: impl ToString) -> Self` | Deletes a page. |
| `json(value: &T) -> Self` | Sends something as JSON. |
| `text(text: impl ToString) -> Self` | Sends a plain text. |
| `query(name: impl ToString, value: impl ToString) -> Self` | Adds `name=value` after the `?` of the address. The client escapes them. |
| `header(name: impl ToString, value: impl ToString) -> Self` | Adds a header. `Accept`, `User-Agent`, `If-None-Match` and `If-Modified-Since` go always; any other, such as `Authorization`, only when the permission `web` lists it in `headers`. |
| `tag(tag: impl ToString) -> Self` | A text of yours that comes back in `reply.tag`. |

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

## Scrollbar

The bar of what is scrolled. For all the window with `ui.scrollbar(Scrollbar::classic())`, or for one thing with `ui.list(200, |ui| …).scrollbar(…)`. Each of its parts is painted as you want, and those you say nothing about stay as they were: `Scrollbar::new().width(12).track(Color::WHITE).thumb(Style::new().color(Color::BLUE).round(6))`.

| Method | What it does |
|---|---|
| `Scrollbar::new() -> Self` | The thin one that the windows of plugins have when you say nothing. |
| `Scrollbar::classic() -> Self` | The one of the client, with an arrow at each end, as in the editor of looks or in the catalogue. |
| `Scrollbar::hidden() -> Self` | None: it is scrolled only with the wheel or by dragging what it has. |
| `width(pixels: u32) -> Self` | How thick it is, from 3 to 40 pixels. |
| `track(style: impl Into<Style>) -> Self` | How the track is painted, where the thumb moves. |
| `thumb(style: impl Into<Style>) -> Self` | How the thumb is painted, the part that is dragged. |
| `buttons(length: u32, style: impl Into<Style>) -> Self` | Two buttons of this length, painted alike: `.buttons(16, Style::new().color(Color::GREY).arrow(Color::WHITE))`. |
| `button_pair(length: u32, before: impl Into<Style>, after: impl Into<Style>) -> Self` | Two buttons of this length, each one with its style: the one that goes back and the one that goes on. |
| `without_buttons() -> Self` | Takes away the arrows of `Scrollbar::classic()`. |
| `buttons_together() -> Self` | Puts both buttons together at the end. |
| `thumb_length(pixels: u32) -> Self` | A thumb that always has this length, instead of a longer one the more is seen. |
| `least_thumb(pixels: u32) -> Self` | The least the thumb measures, however much there is to scroll. |
| `ends(before: u32, after: u32) -> Self` | The empty pixels before the bar begins and after it ends. |
| `gap(pixels: u32) -> Self` | The empty pixels between the bar and what it scrolls. |
| `before() -> Self` | On the left instead of on the right, or above instead of below in `ui.across`. |
| `over() -> Self` | Over what it scrolls, without taking room from it. |
| `always() -> Self` | Always there, also when there is nothing to scroll. |
| `while_hovered() -> Self` | There only while the pointer is over what it scrolls. |

## Shape

What one thing of a canvas is.

| One of | What it is |
|---|---|
| `Line{ to: Point, width: u32 }` | A line to another point. |
| `Path{ points: Vec<Point>, width: u32, is_curved: bool, fills_to: Option<i32> }` | A line that goes through several points, counted from its own. |
| `Rect{ width: u32, height: u32, round: u32 }` | A rectangle. |
| `Circle{ radius: u32 }` | A circle around its point. |
| `Polygon(Vec<Point>)` | A shape with these corners, counted from its point. |
| `Text{ text: String, size: u32, is_bold: bool, is_centred: bool }` | A text. |
| `Image(Image)` | A picture of the plugin. |
| `FurniIcon(String)` | The icon of a furni, by its name in the furni list. |
| `Furni(String, FurniLook)` | A furni as it is in the room, by its name in the furni list. |
| `Avatar{ figure: String, facing: Direction, is_head: bool }` | An avatar or its head. |
| `Badge(String)` | A badge, by its code. |
| `ClientImage(String)` | A picture of the client, by its name. |
| `Part{ of: Whole, from: Point, width: u32, height: u32 }` | A part of a picture: where it begins in it and its size. |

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

## Side

A side of something.

| One of | What it is |
|---|---|
| `Left` | On the left. |
| `Top` | At the top. |
| `Right` | On the right. |
| `Bottom` | At the bottom. |

## Sight

How a canvas is seen: what `canvas.sight(…)` ties to a field. Change it to move the drawing or to see it larger, such as from a button of yours.

| Field | What it is |
|---|---|
| `zoom: u32` | How many times larger it is seen. |
| `corner: Point` | The point of the drawing that is in the corner above on the left. |
| `width: u32` | How wide the canvas is in the window, in pixels. The client says it, and nothing changes when you do. |
| `height: u32` | How high the canvas is in the window, in pixels. |

| Method | What it does |
|---|---|
| `zoom_to(zoom: u32)` | Sees it so many times larger, with the same thing in the middle. |
| `show(corner: impl Into<Point>, (width, height): (u32, u32), most_zoom: u32)` | Puts a part of the drawing in the middle, by its corner, its width and its height, as large as it fits up to so many times. |

## Sketch

Where the closure of `ui.canvas` draws. What is drawn later goes over what was before.

| Method | What it does |
|---|---|
| `layer(key: impl Hash, view: impl FnOnce(&mut Self))` | Draws a part that only runs again when its key changes, for a drawing with many things. The key is all that the part depends on: `draw.layer(&self.heights, \|draw\| …)`. With one for each line of a map, only the lines that change cost anything. |
| `line(from: impl Into<Point>, to: impl Into<Point>) -> Drawn` | A line from one point to another: `draw.line((0, 0), (40, 25)).color(Color::RED).width(2)`. |
| `path(points: impl IntoIterator<Item = P>) -> Drawn` | A line that goes through these points, up to 1000, with soft edges and round corners, such as the one of a chart: `draw.path(points).curved().fill_to(200)`. |
| `rect(corner: impl Into<Point>, (width, height): (u32, u32)) -> Drawn` | A rectangle, by its corner above on the left, its width and its height. |
| `circle(middle: impl Into<Point>, radius: u32) -> Drawn` | A circle, by its middle. |
| `polygon(corners: impl IntoIterator<Item = P>) -> Drawn` | A shape with these corners, up to 64: `draw.polygon([(0, 8), (16, 0), (32, 8), (16, 16)])` is a tile. |
| `text(text: impl ToString, corner: impl Into<Point>) -> Drawn` | A text, by its corner above on the left. |
| `image(image: Image, corner: impl Into<Point>) -> Drawn` | A picture of the plugin, by its corner above on the left: `draw.image(image!("tree.png"), (40, 25))`. |
| `client_image(name: impl ToString, corner: impl Into<Point>) -> Drawn` | A picture of the client, by its corner above on the left, to draw something as the client does. Its name is the one it has as the `src` of a view: `draw.client_image("floor_editor_tile_base_png", (40, 25))`. |
| `furni_icon(name: impl ToString, middle: impl Into<Point>) -> Drawn` | The icon of a furni by its name in the furni list, with its middle there. |
| `furni(name: impl ToString, look: FurniLook, middle: impl Into<Point>) -> Drawn` | A furni by its name in the furni list, as it is in the room, with its middle there. |
| `avatar(look: &Look, middle: impl Into<Point>) -> Drawn` | An avatar with this look, with its middle there. |
| `head(look: &Look, middle: impl Into<Point>) -> Drawn` | The head of an avatar with this look, with its middle there. |
| `badge(code: impl ToString, middle: impl Into<Point>) -> Drawn` | A badge by its code, with its middle there. |

## Slot

A square that has just been drawn: what it shows, and what the player did with it.

| Method | What it does |
|---|---|
| `furni(class: impl ToString) -> Self` | Shows the icon of a furni, by its class. |
| `color(color: impl Into<Option<Color>>) -> Self` | The colour of the furni it shows, for the blocks of the Builders Club. |
| `furni_view(class: impl ToString, view: FurniLook) -> Self` | Shows a furni small, as it is in the room, turned, with a state and painted as its `FurniLook` says. |
| `image(image: Image) -> Self` | Shows a picture of the plugin, of up to 34 by 34. |
| `icon(icon: impl Into<Option<Icon>>) -> Self` | Shows an icon, or nothing, such as the one the player chose with `ui.icon`. |
| `badge(code: impl ToString) -> Self` | Shows a badge, by its code. |
| `head(look: &Look) -> Self` | Shows the head of somebody. |
| `label(text: impl ToString) -> Self` | A very short text in the corner above, such as the key that uses it. |
| `count(count: u32) -> Self` | How many there are of it, in the corner below. With 0 it looks grey. |
| `mark(image: Image) -> Self` | A small picture of the plugin in the corner below, in the place of how many there are. |
| `active(is_active: bool) -> Self` | Lights it up, for the one that is in use. |
| `tip(text: impl ToString) -> Self` | Shows this text while the mouse is over it. |
| `touched() -> Option<SlotTouch>` | What the player has just done with it. |

## SlotTouch

What the player did with a slot.

| One of | What it is |
|---|---|
| `Clicked` | They clicked it. |
| `ClickedRight` | They clicked it with the right button. |
| `Dropped(Carried)` | They left on it what went with the pointer: a furni, a bot or a pet. |
| `Moved(u32)` | They dragged to it another slot of the same view, with this number. |
| `PulledOut` | They dragged it out of the view and still hold the button. What you take with the pointer now, as with `Inventory.find("throne").place()`, is placed where they release it. |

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

## Style

How a box, a control or a part of a scroll bar is painted, with what CSS has: colours that pass one into another, a picture, borders, round corners, margins, a shadow, and how all that changes under the pointer. A colour or a picture alone is a style too: `.thumb(Color::RED)`, `.thumb(image!("thumb.png"))`. `Style::new().color(Color::RED).round(6).hovered(|style| style.color(Color::ORANGE))`

| Method | What it does |
|---|---|
| `Style::new() -> Self` | Nothing yet: it is transparent. |
| `color(color: Color) -> Self` | One colour. |
| `fade(colors: impl IntoIterator<Item = Color>) -> Self` | Colours that pass one into another from top to bottom: `.fade([Color::WHITE, Color::GREY])`. |
| `fade_sideways(colors: impl IntoIterator<Item = Color>) -> Self` | Colours that pass one into another from left to right. |
| `opacity(percent: u8) -> Self` | How much it is seen, from 0 to 100. |
| `image(image: Image) -> Self` | A picture of yours over its colour, stretched to fill it. |
| `stretch_middle(edges: u32) -> Self` | Stretches only the middle of the picture: these pixels of each side stay as they are, so its corners and its edges look right in any size. |
| `repeated() -> Self` | Repeats the picture instead of stretching it. |
| `centred() -> Self` | Leaves the picture as it is, in the middle: for the mark of a thumb or the arrow of a button. |
| `border(color: Color, pixels: u32) -> Self` | A border of this colour and this many pixels. |
| `border_on(side: Side, color: Color, pixels: u32) -> Self` | The border of one side. |
| `round(pixels: u32) -> Self` | How round its corners are, in pixels. |
| `round_each(pixels: [u32; 4]) -> Self` | How round each corner is, clockwise from the one at the top left. |
| `smooth() -> Self` | Draws its round corners with soft edges, and not with whole pixels as the client does. |
| `inset(pixels: u32) -> Self` | The empty pixels around it. It can be clicked there too. |
| `inset_each(pixels: [u32; 4]) -> Self` | The empty pixels on the left, at the top, on the right and at the bottom. |
| `shadow(color: Color, right: i32, down: i32) -> Self` | A shadow this many pixels to the right and down. Leave room for it with `.inset(…)`. |
| `ink(color: Color) -> Self` | The colour of what is written in it. |
| `arrow(color: Color) -> Self` | The arrow of a button of a bar, which points where the button goes. |
| `hovered(change: impl FnOnce(Self) -> Self) -> Self` | What changes while the pointer is over it. It starts from how it is so far, so say it at the end. |
| `pressed(change: impl FnOnce(Self) -> Self) -> Self` | What changes while it is pressed or dragged. When you do not say it, it is as under the pointer. |
| `disabled(change: impl FnOnce(Self) -> Self) -> Self` | What changes when there is nothing to do with it, as in a bar that has nothing to scroll. |
| `focused(change: impl FnOnce(Self) -> Self) -> Self` | What changes in a field while it is being written. |
| `chosen(change: impl FnOnce(Self) -> Self) -> Self` | What changes in the open tab, or in the row of a list that is `active`. When you do not say it, it is as under the pointer. |

## TabPaint

How a tab of the friend bar is painted.

| Field | What it is |
|---|---|
| `color: Option<Color>` | Its colour, or its own. |
| `frame: Option<Color>` | The colour of the frame round it. The tabs together with the same one share it. |

## Talk

Something to say to the AI: `Talk::new("You decorate rooms.").with(RoomTools).say("Where do I put the sofa?")`.

| Constant | What it is |
|---|---|
| `Talk::HABITS` | What the AI is told about its tools when you say nothing else, so that it takes few steps and costs the player less. |

| Field | What it is |
|---|---|
| `name: String` | Its name, which tells it from the other talks of the plugin. It is empty when there is only one. |
| `instructions: String` | Who the AI is and what it has to do. Only those of the first time count, until the talk is forgotten. |
| `words: String` | What is said to it now. |
| `model: Option<String>` | The model it asks for, if it asks for one. |
| `habits: String` | How it works with the tools. It goes after the instructions when the talk has any tool, and it is `Talk::HABITS` until it is changed. |

| Method | What it does |
|---|---|
| `Talk::new(instructions: impl ToString) -> Self` | A talk with these instructions: who the AI is, what it has to do and what it must not. |
| `named(name: impl ToString) -> Self` | Gives it a name, to have more than one. |
| `with(_: G) -> Self` | Adds a group of tools that is ready to use, such as `RoomTools`. |
| `model(name: impl ToString) -> Self` | Asks for a model by its name: one that is fast for what is easy, or one that thinks more. It can change each time. If the player has chosen one for this plugin, theirs is used. If no service they have connected has the one you ask for, it is the one they use in general. `reply.model` says which one it was. |
| `habits(habits: impl ToString) -> Self` | Changes how it works with the tools: `Talk::HABITS` is what it is told until then. With an empty text it is told nothing. |
| `shows_itself() -> Self` | Your plugin shows what the AI is doing, with `Ai.progress(…)`, so the client does not put its strip at the top of the screen. The player can still stop it in the page of your plugin. |
| `say(words: impl ToString) -> Self` | What is said to the AI. |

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

## ToolGroup

A group of tools that is ready to use: `Talk::new("…").with(RoomTools)`.

## ToolInput

What a method with `#[tool]` can receive. `#[derive(ToolInput)]` makes one of a struct of the plugin.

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

## TraxPack

A pack of samples of the sound machine.

| Field | What it is |
|---|---|
| `id: i32` | Its number. |
| `name: String` | Its name in this hotel. |
| `code: String` | The code of its furni, for `draw.furni_icon`. |
| `color: Color` | Its colour, as in the Wired that plays samples. |
| `samples: Vec<i32>` | Its nine samples, in order, by their number. |

## TraxState

How the song of `Sounds.play_trax` goes.

| One of | What it is |
|---|---|
| `Loading` | It waits: for its samples, which are downloaded the first time, or for another sound that goes first. |
| `Playing(f32)` | It is heard, and this is the second it is at. |
| `Over` | It ended, there was nothing to hear, or another plugin plays its own. |
| `Failed` | It cannot be heard: one of its samples did not arrive, or its text is too long. |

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
| `wired_value(name: &str) -> Option<i64>` | What one variable of the wired is worth for them, by its name, when the client knows it. |  |
| `ask_wired_values()` | Asks the hotel for the values of the wired they have. They arrive at the event `wired_values`. |  |
| `set_wired_value(variable: impl ToString, value: i32)` | Changes one of the values of the wired it has: `Wired.set_value` tells more. | [wired](permissions.md#wired) |

## WallSpot

A place on a wall, with the numbers the hotel uses.

| Field | What it is |
|---|---|
| `tile: Tile` | The tile behind the wall. |
| `side: WallSide` | Which of its walls. |
| `across: i32` | How many pixels to the right it is in that tile of the wall, from 0 to 32. |
| `down: i32` | How many pixels down it is. It can be under 0. |

## Whole

The picture a part is taken from.

| One of | What it is |
|---|---|
| `Image(Image)` | One of the plugin. |
| `ClientImage(String)` | One of the client, by its name. |

## WiredAnswer

What came of reading or setting up a box of the wired.

| Field | What it is |
|---|---|
| `furni: FurniId` | Which box. |
| `found: Option<WiredBox>` | How it is now. Nothing when it is not a box that can be set up. |
| `warning: Option<String>` | What the window of the box asks the player before saving something like this, such as that it is a lot of work for the room. It is saved all the same. |
| `problem: Option<String>` | Why it could not be done, in the language of the hotel when the hotel says it. |

## WiredBox

How a box of the wired is set up, with the same fields as its window.

| Field | What it is |
|---|---|
| `furni: FurniId` | Which one it is. |
| `kind: WiredKind` | What it is. |
| `name: String` | Its name, in the language of the hotel. |
| `picks_furni: bool` | Whether furni are chosen for it. |
| `picks_twice: bool` | Whether it has a second list of furni. |
| `most_furni: u32` | How many furni each list takes. |
| `picked: Vec<FurniId>` | The furni that are chosen. |
| `picked_second: Vec<FurniId>` | The ones of its second list. |
| `fields: Vec<WiredField>` | The rest of its window, in the same order. |

| Method | What it does |
|---|---|
| `field(title: &str) -> Option<&WiredField>` | The field with this title, in capitals or not. |

## WiredChange

What changes in a box of the wired: `WiredChange::new().pick(&[lever]).choose(4, 1)`. What is not said stays as it was.

| Method | What it does |
|---|---|
| `WiredChange::new() -> Self` | Nothing changes until something is added. |
| `pick(furni: &[F]) -> Self` | The furni that are chosen, in the place of those it had. |
| `pick_second(furni: &[F]) -> Self` | The furni of its second list, in the place of those it had. |
| `choose(field: u32, option: u32) -> Self` | Chooses an option of the field with this number, from 0. |
| `mark(field: u32, option: u32, is_marked: bool) -> Self` | Marks or unmarks a box of a field, from 0. |
| `write(field: u32, text: impl ToString) -> Self` | Writes a number, a text or the name of a variable in a field. |
| `area(field: u32, corners: Option<(Tile, Tile)>) -> Self` | Gives a field its part of the floor, by two opposite corners, or none. |
| `tiles(field: u32, tiles: &[Tile]) -> Self` | Gives a field its tiles, counted from the furni or the user it looks around. |

## WiredField

Something that is chosen or written in a box of the wired.

| Field | What it is |
|---|---|
| `number: u32` | What tells it from the others of the box, to change it. It is always the same in the boxes of a kind. |
| `title: String` | Its title, in the language of the hotel. |
| `value: WiredFieldValue` | What it has now and what it takes. |

## WiredFieldValue

What a field of a box of the wired has, and what it takes.

| One of | What it is |
|---|---|
| `Choice{ options: Vec<String>, chosen: Option<u32>, }` | One of several options. |
| `Marks{ options: Vec<(String, bool)>, }` | Boxes that are marked or not. |
| `Number{ text: String, least: String, most: String, }` | A number, as it is written in the window: seconds can have a half. |
| `Text{ text: String, longest: u32, }` | A text. |
| `Variable{ name: String, options: Vec<String>, }` | A variable of the wired, by its name. |
| `NumberOrVariable{ text: String, options: Vec<String>, }` | A number or the name of a variable. |
| `Area{ corners: Option<(Tile, Tile)>, }` | A part of the floor of the room. |
| `Tiles{ tiles: Vec<Tile>, reach: u32, }` | Tiles around something, as it is drawn in the boxes that look around a furni or a user. |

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
