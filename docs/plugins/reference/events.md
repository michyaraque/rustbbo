# Events

This page is written from the code. Do not change it by hand.

Every method you can write in `#[events] impl Events for …`. With `&mut` it has not happened yet: `cancel()` stops it, and the fields that say so can be changed. With `&` it already happened.

**Ai**: [ai_reply](#ai_reply), [ai_tool](#ai_tool)

**Belongings**: [inventory_loaded](#inventory_loaded), [furni_arrived](#furni_arrived), [furni_gone](#furni_gone), [badge_arrived](#badge_arrived), [pet_arrived](#pet_arrived), [bot_arrived](#bot_arrived), [payment](#payment), [trade_asked](#trade_asked), [trade_opened](#trade_opened), [trade_changed](#trade_changed), [trade_completed](#trade_completed), [trade_closed](#trade_closed)

**Camera**: [zoom](#zoom), [mirror](#mirror), [room_show](#room_show), [wired_click](#wired_click), [snow_war](#snow_war), [photo_taken](#photo_taken)

**Chat**: [chat](#chat), [speak](#speak), [typing](#typing), [chat_written](#chat_written), [complete](#complete), [chat_blocked](#chat_blocked)

**Collectibles**: [collections](#collections)

**Friends**: [friend_online](#friend_online), [friend_offline](#friend_offline), [friend_request](#friend_request), [private_message](#private_message), [send_private_message](#send_private_message), [invitation](#invitation), [friend_bar_clicked](#friend_bar_clicked)

**Furni**: [furni_added](#furni_added), [furni_changed](#furni_changed), [furni_moved](#furni_moved), [furni_removed](#furni_removed), [use_furni](#use_furni), [place_furni](#place_furni), [move_furni](#move_furni), [pick_up_furni](#pick_up_furni)

**Groups**: [my_groups](#my_groups), [group](#group), [group_members](#group_members), [forum_opened](#forum_opened)

**Market**: [shop_pages](#shop_pages), [shop_offers](#shop_offers), [market_found](#market_found), [market_prices](#market_prices), [market_sales](#market_sales)

**Mood_light**: [moods](#moods)

**Movement**: [moved](#moved), [user_moved](#user_moved), [user_arrived](#user_arrived), [user_posed](#user_posed)

**My_room**: [room_settings](#room_settings), [room_rights](#room_rights), [room_bans](#room_bans)

**Navigator**: [found_rooms](#found_rooms), [room_search](#room_search), [navigator_results](#navigator_results)

**Notifications**: [wardrobe](#wardrobe), [notification](#notification), [hotel_alert](#hotel_alert), [moderator_alert](#moderator_alert), [sound](#sound), [song_started](#song_started), [collectible_looks](#collectible_looks), [featured_looks](#featured_looks)

**Packets**: [packet_in](#packet_in), [packet_out](#packet_out)

**Pets**: [pet_care](#pet_care), [pet_orders](#pet_orders)

**Pointer**: [click](#click), [double_click](#double_click), [right_click](#right_click), [hover](#hover), [key_pressed](#key_pressed), [key_released](#key_released)

**Progress**: [achievements](#achievements), [quests](#quests), [daily_tasks](#daily_tasks), [achievement_unlocked](#achievement_unlocked), [quest_advanced](#quest_advanced), [quest_completed](#quest_completed), [task_advanced](#task_advanced), [track_advanced](#track_advanced), [prize_won](#prize_won)

**Quiz**: [quiz_asked](#quiz_asked), [quiz_voted](#quiz_voted), [quiz_finished](#quiz_finished), [poll_offered](#poll_offered)

**Room**: [walk](#walk), [turn](#turn), [arrived](#arrived), [enter_room](#enter_room), [room_entered](#room_entered), [room_left](#room_left), [room_change](#room_change)

**Started**: [started](#started), [settings_changed](#settings_changed)

**Texts**: [text_shown](#text_shown), [message_shown](#message_shown), [words_clicked](#words_clicked)

**Users**: [user_entered](#user_entered), [user_left](#user_left), [user_changed](#user_changed), [user_renamed](#user_renamed), [user_danced](#user_danced), [user_expressed](#user_expressed), [user_signed](#user_signed), [user_effect](#user_effect), [doorbell](#doorbell), [user_typing](#user_typing), [user_away](#user_away), [user_hand_item](#user_hand_item), [user_respected](#user_respected), [badges](#badges), [profile](#profile), [wear](#wear)

**Web**: [web_page](#web_page), [web_reply](#web_reply)

**Windows**: [page_opening](#page_opening), [page_opened](#page_opened), [page_closed](#page_closed), [answered](#answered), [floor_plan](#floor_plan)

**Wired**: [wired_value](#wired_value), [wired_values](#wired_values), [wired_variables](#wired_variables), [wired_box](#wired_box), [wired_load](#wired_load), [wired_errors](#wired_errors)

## Ai events

### ai_reply

```
fn ai_reply(&mut self, reply: &AiReply)
```

The AI has answered what you said with `Ai.ask(…)`, or could not. Permission: [ai](permissions.md#ai).

| Field | What it is |
|---|---|
| `talk: String` | The name of the talk. |
| `text: String` | What it says. |
| `failure: Option<String>` | Why there is no answer, in the language of the player. |
| `model: String` | The name of the model that answered. |
| `tokens_read: u32` | How many tokens it has read for the first time for this answer, with its tools. A token is some letters, and it is what the player pays for. |
| `tokens_reused: u32` | How many it has read again, which the services that remember them charge at a small part of their price. |
| `tokens_written: u32` | How many tokens it has written for this answer, with its tools. |

### ai_tool

```
fn ai_tool(&mut self, tool: &AiTool)
```

The AI has used one of the tools of a talk, and goes on. Permission: [ai](permissions.md#ai).

| Field | What it is |
|---|---|
| `talk: String` | The name of the talk. |
| `tool: String` | The name of the tool, such as `count_furni`. |
| `note: String` | What the AI said it was going to do, in the language of the player. It can be empty. |
| `given: String` | What it gave to the tool, as JSON. |
| `answer: String` | What the tool answered. |
| `is_fine: bool` | Whether it worked. If not, `answer` says why, and the AI has been told. |

## Belongings events

### inventory_loaded

```
fn inventory_loaded(&mut self, loaded: &InventoryLoaded)
```

A part of the inventory you asked for has arrived. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `part: Belongings` | Which one. |

### furni_arrived

```
fn furni_arrived(&mut self, arrived: &FurniArrived)
```

You have a furni more in the inventory. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `furni: OwnedFurni` | The new furni. |

### furni_gone

```
fn furni_gone(&mut self, gone: &FurniGone)
```

You have a furni less in the inventory. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `furni: OwnedFurni` | The one you do not have any more. |

### badge_arrived

```
fn badge_arrived(&mut self, arrived: &BadgeArrived)
```

You have a new badge. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `badge: OwnedBadge` | The new badge. |

### pet_arrived

```
fn pet_arrived(&mut self, arrived: &PetArrived)
```

You have a pet more in the inventory. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `pet: OwnedPet` | The new pet. |

### bot_arrived

```
fn bot_arrived(&mut self, arrived: &BotArrived)
```

You have a bot more in the inventory. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `bot: OwnedBot` | The new bot. |

### payment

```
fn payment(&mut self, payment: &Payment)
```

You have gained or spent some money. Permission: [purse](permissions.md#purse).

| Field | What it is |
|---|---|
| `currency: Currency` | Which one. |
| `before: i32` | What you had. |
| `now: i32` | What you have now. |

| Method | What it does |
|---|---|
| `difference() -> i32` | What you have gained, or lost when it is less than zero. |

### trade_asked

```
fn trade_asked(&mut self, asked: &mut TradeAsked)
```

You are about to ask somebody for a trade. `cancel()` stops it. Permission: [see_trade](permissions.md#see_trade).

| Field | What it is |
|---|---|
| `name: String` | The name of the other one. |

### trade_opened

```
fn trade_opened(&mut self, opened: &mut TradeOpened)
```

A trade is about to open, asked by you or by the other one. `cancel()` stops it. Permission: [see_trade](permissions.md#see_trade).

| Field | What it is |
|---|---|
| `name: String` | The name of the other one. |
| `was_asked_by_them: bool` | Whether it was the other one who asked. |

### trade_changed

```
fn trade_changed(&mut self, changed: &TradeChanged)
```

Something of the open trade has changed. Permission: [see_trade](permissions.md#see_trade).

| Field | What it is |
|---|---|
| `trade: TradeState` | How it is now. |

### trade_completed

```
fn trade_completed(&mut self, completed: &TradeCompleted)
```

A trade has ended well. Permission: [see_trade](permissions.md#see_trade).

| Field | What it is |
|---|---|
| `trade: TradeState` | What each one has given. |

### trade_closed

```
fn trade_closed(&mut self, closed: &TradeClosed)
```

A trade has been closed without exchanging anything. Permission: [see_trade](permissions.md#see_trade).

| Field | What it is |
|---|---|
| `name: String` | The name of the other one. |

## Camera events

### zoom

```
fn zoom(&mut self, zoom: &mut ZoomChange)
```

The room is about to be seen closer or further. `cancel()` stops it.

| Field | What it is |
|---|---|
| `from: Zoom` | How close it is seen now. |
| `to: Zoom` | How close it will be seen. You can change it. |
| `by_wheel: bool` | Whether it was the wheel of the mouse, and not a button or a command. |

### mirror

```
fn mirror(&mut self, mirror: &mut Mirror)
```

The room is about to be turned as in a mirror. `cancel()` stops it.

| Field | What it is |
|---|---|
| `mirrored: bool` | Whether it will be seen as in a mirror. |

### room_show

```
fn room_show(&mut self, start: &mut RoomShowStart)
```

The whole room is about to turn, shake or light up. `cancel()` stops it.

| Field | What it is |
|---|---|
| `show: RoomShow` | What it will do. |

### wired_click

```
fn wired_click(&mut self, click: &mut WiredClick)
```

A wired is about to know that you clicked a user. Cancel it to open their menu instead. `cancel()` stops it. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: Option<User>` | The user you clicked. Nothing when it is a bot or a pet. |

### snow_war

```
fn snow_war(&mut self, change: &SnowWarChange)
```

A SnowWar match started, went on or finished.

| Field | What it is |
|---|---|
| `now: Option<SnowWarMatch>` | How the match goes now. Nothing when it is over and you left. |

### photo_taken

```
fn photo_taken(&mut self, photo: &PhotoTaken)
```

You have taken a photo with the camera.

| Field | What it is |
|---|---|
| `photos: u32` | How many photos the camera has now, with this one. |
| `is_full: bool` | Whether no more fit: the next one takes the place of another. |

## Chat events

### chat

```
fn chat(&mut self, line: &mut Line)
```

Somebody said something in the room, before it is shown. `cancel()` stops it. Permission: [chat](permissions.md#chat).

| Field | What it is |
|---|---|
| `user: Option<User>` | Who said it, when it was a user. |
| `name: String` | The name of who said it, also when it is a pet or a bot. |
| `speaker: Speaker` | Whether a user, a pet or a bot said it. |
| `is_mine: bool` | Whether it was you. |
| `text: String` | What was said. You can change it. |
| `voice: Voice` | Whether it was said, shouted or whispered. |
| `bubble: Bubble` | The bubble it is shown with. You can change it. |
| `text_color: Option<Color>` | Another colour for the text. |
| `bubble_color: Option<Color>` | Another colour for the part of the bubble that takes the one of the clothes. |
| `only_history: bool` | Leaves it out of the screen, but not out of the history. |

| Method | What it does |
|---|---|
| `Line::said(name: &str, text: &str) -> Self` | A plain line somebody says, for the tests of a plugin. |
| `contains(words: &str) -> bool` | Whether the text has these words, in capitals or not. |
| `forget_color()` | Takes away the colour that whoever speaks gave to the text. |

### speak

```
fn speak(&mut self, speech: &mut Speech)
```

You are about to say something in the room. `cancel()` stops it. Permission: [speak](permissions.md#speak).

| Field | What it is |
|---|---|
| `text: String` | What you say. You can change it. |
| `voice: Voice` | Whether you say it, shout it or whisper it. You can change it. |
| `to: String` | The name of the user you whisper to. It is empty when you do not whisper. You can change it. |
| `bubble: Bubble` | The bubble it goes with. You can change it. |

| Method | What it does |
|---|---|
| `contains(words: &str) -> bool` | Whether the text has these words, in capitals or not. |
| `is_command() -> bool` | Whether it is a command for the room, like `:sit`. |

### typing

```
fn typing(&mut self, typing: &mut Typing)
```

The others are about to see that you are writing, or that you stopped. `cancel()` stops it.

| Field | What it is |
|---|---|
| `is_typing: bool` | Whether you started, or stopped. |

### chat_written

```
fn chat_written(&mut self, written: &Written)
```

The text of the chat box changed. Permission: [speak](permissions.md#speak).

| Field | What it is |
|---|---|
| `text: String` | What is written now. |

### complete

```
fn complete(&mut self, completion: &mut Completion)
```

Tab was pressed in the chat box: add what it can be completed with. `cancel()` stops it. Permission: [speak](permissions.md#speak).

| Field | What it is |
|---|---|
| `text: String` | What is written. |
| `options: Vec<String>` | The texts Tab goes through, one with each press. Add yours whole: `:give Pip`. |

### chat_blocked

```
fn chat_blocked(&mut self, blocked: &Blocked)
```

You wrote too fast and cannot speak for a while.

| Field | What it is |
|---|---|
| `seconds: u32` | How long it takes. |

## Collectibles events

### collections

```
fn collections(&mut self, collections: &Collections)
```

Your collections arrived, after `Collectibles.ask()`. Permission: [inventory](permissions.md#inventory).

| Field | What it is |
|---|---|
| `collections: Vec<Collection>` | Each one of them, also those where you have nothing yet. |
| `score: CollectorScore` | Your points and your level. |

## Friends events

### friend_online

```
fn friend_online(&mut self, friend: &Friend)
```

A friend has come to the hotel. Permission: [friends](permissions.md#friends).

It receives a [Friend](things.md#friend).

### friend_offline

```
fn friend_offline(&mut self, friend: &Friend)
```

A friend has left the hotel. Permission: [friends](permissions.md#friends).

It receives a [Friend](things.md#friend).

### friend_request

```
fn friend_request(&mut self, request: &FriendRequest)
```

Somebody asks to be your friend. Permission: [friends](permissions.md#friends).

It receives a [FriendRequest](things.md#friendrequest).

### private_message

```
fn private_message(&mut self, message: &mut PrivateMessage)
```

A private message has arrived and is about to be shown. `cancel()` stops it. Permission: [messages](permissions.md#messages).

| Field | What it is |
|---|---|
| `chat: i32` | The number of the conversation: the account of the friend, or a group when it is less than 0. |
| `from: i32` | The account number of who writes it. |
| `name: String` | The name of who writes it. |
| `text: String` | What it says. You can change it. |

| Method | What it does | Permission |
|---|---|---|
| `is_group() -> bool` | Whether it is of the chat of a group. |  |
| `answer(text: impl ToString)` | Answers in the same conversation. | [messages](permissions.md#messages) |

### send_private_message

```
fn send_private_message(&mut self, message: &mut PrivateMessage)
```

You are about to send a private message. `cancel()` stops it. Permission: [messages](permissions.md#messages).

| Field | What it is |
|---|---|
| `chat: i32` | The number of the conversation: the account of the friend, or a group when it is less than 0. |
| `from: i32` | The account number of who writes it. |
| `name: String` | The name of who writes it. |
| `text: String` | What it says. You can change it. |

| Method | What it does | Permission |
|---|---|---|
| `is_group() -> bool` | Whether it is of the chat of a group. |  |
| `answer(text: impl ToString)` | Answers in the same conversation. | [messages](permissions.md#messages) |

### invitation

```
fn invitation(&mut self, invitation: &mut Invitation)
```

A friend invites you to a room. `cancel()` stops it. Permission: [messages](permissions.md#messages).

| Field | What it is |
|---|---|
| `id: i32` | The account number of the friend. |
| `name: String` | Their name. |
| `text: String` | What they say. You can change it. |

### friend_bar_clicked

```
fn friend_bar_clicked(&mut self, click: &FriendBarClick)
```

You clicked a tab that the plugin added with `FriendBar.arrange(…)`. Nothing changes by itself: arrange the bar again, open a window or do what the tab is for.

| Field | What it is |
|---|---|
| `tab: u32` | The number it was given in `bar.tab(…)`. |

## Furni events

### furni_added

```
fn furni_added(&mut self, added: &FurniAdded)
```

Somebody put a furni in the room.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni. |

### furni_changed

```
fn furni_changed(&mut self, changed: &FurniChanged)
```

A furni changed its state.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni, with its new state. |

### furni_moved

```
fn furni_moved(&mut self, moved: &FurniMoved)
```

A furni moved or turned.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni, in its new place. |
| `from: Option<Tile>` | The tile where it was, when it is on the floor. |

### furni_removed

```
fn furni_removed(&mut self, removed: &FurniRemoved)
```

Somebody picked a furni up.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni, as it was. |

### use_furni

```
fn use_furni(&mut self, used: &mut UseFurni)
```

You are about to use a furni. `cancel()` stops it.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni. |

### place_furni

```
fn place_furni(&mut self, place: &mut PlaceFurni)
```

You are about to put a furni in the room. `cancel()` stops it.

| Field | What it is |
|---|---|
| `class: Option<FurniClass>` | What it is, when the client knows it. |
| `tile: Option<Tile>` | The tile where it will be. Nothing when it goes on a wall. |
| `direction: Direction` | Where it will look. |

| Method | What it does |
|---|---|
| `fits() -> bool` | Whether the hotel lets it be there. On a wall it always does. |

### move_furni

```
fn move_furni(&mut self, moved: &mut MoveFurni)
```

You are about to move or turn a furni. `cancel()` stops it. Permission: [furni](permissions.md#furni).

| Field | What it is |
|---|---|
| `furni: Furni` | The furni, where it is now. |
| `tile: Tile` | The tile where it will be. You can change it. |
| `direction: Direction` | Where it will look. You can change it. |

### pick_up_furni

```
fn pick_up_furni(&mut self, picked: &mut PickUpFurni)
```

You are about to pick a furni up. `cancel()` stops it.

| Field | What it is |
|---|---|
| `furni: Furni` | The furni. |

## Groups events

### my_groups

```
fn my_groups(&mut self, groups: &MyGroups)
```

Your groups arrived, after `Groups.ask_mine()`. Permission: [groups](permissions.md#groups).

| Field | What it is |
|---|---|
| `groups: Vec<GroupEntry>` | All of them. |

### group

```
fn group(&mut self, group: &Group)
```

The group you asked for with `Groups.ask(id)` arrived.

| Field | What it is |
|---|---|
| `id: i32` | The number of the group. |
| `name: String` | Its name. |
| `description: String` | What it says about itself. |
| `badge: String` | The code of its badge. |
| `room: i32` | The number of its room. |
| `room_name: String` | The name of its room. |
| `owner: String` | The name of its owner. |
| `created: String` | The day it was made, as the hotel writes it. |
| `members: u32` | How many members it has. |
| `door: GroupDoor` | Who may enter. |
| `my_role: GroupRole` | What you are in it. |
| `is_favourite: bool` | Whether you show it on your avatar. |
| `has_forum: bool` | Whether it has a forum. |

### group_members

```
fn group_members(&mut self, members: &GroupMembers)
```

The members you asked for with `Groups.ask_members(id, page)` arrived.

| Field | What it is |
|---|---|
| `group: i32` | The number of the group. |
| `page: u32` | Which page it is. The first one is 0. |
| `pages: u32` | How many pages there are. |
| `total: u32` | How many members there are in all the pages. |
| `members: Vec<GroupMember>` | Those of this page. |

### forum_opened

```
fn forum_opened(&mut self, forum: &ForumOpened)
```

The forum of a group has been opened.

| Field | What it is |
|---|---|
| `group: i32` | The number of the group. |

## Market events

### shop_pages

```
fn shop_pages(&mut self, found: &ShopPages)
```

The pages of the shop arrived, after `Shop.ask_pages()`. Permission: [shop](permissions.md#shop).

| Field | What it is |
|---|---|
| `pages: Vec<ShopPage>` | Every page, each one after the one that has it inside. |

| Method | What it does |
|---|---|
| `named(words: &str) -> Vec<&ShopPage>` | The pages with these words in their name, in capitals or not. |

### shop_offers

```
fn shop_offers(&mut self, found: &ShopOffers)
```

What a page of the shop sells arrived, after `page.ask_offers()`. Permission: [shop](permissions.md#shop).

| Field | What it is |
|---|---|
| `page: i32` | The number of the page. |
| `offers: Vec<Offer>` | What it sells. |

### market_found

```
fn market_found(&mut self, found: &MarketFound)
```

The offers of the marketplace arrived, after `Market.ask(…)`. Permission: [shop](permissions.md#shop).

| Field | What it is |
|---|---|
| `search: MarketSearch` | What you looked for. |
| `offers: Vec<MarketOffer>` | The furni it has found, each one with its cheapest offer. |

### market_prices

```
fn market_prices(&mut self, prices: &MarketPrices)
```

The prices of a furni arrived, after `Market.ask_prices(…)`. Permission: [shop](permissions.md#shop).

| Field | What it is |
|---|---|
| `name: String` | Its name, in the language of the hotel. |
| `class: String` | The name of its kind, the same in every hotel. |
| `average: i32` | What it has cost these last days. |
| `lowest: i32` | The cheapest one now. |
| `offers: i32` | How many are for sale. |
| `days: Vec<MarketDay>` | The price of each day. |

### market_sales

```
fn market_sales(&mut self, sales: &MarketSales)
```

What you sell arrived, after `Market.ask_sales(…)`. Permission: [shop](permissions.md#shop).

| Field | What it is |
|---|---|
| `state: SaleState` | Which ones you asked for. |
| `credits: i32` | The credits that are waiting for you. |
| `offers: Vec<Sale>` | Each thing you sell. |

## Mood_light events

### moods

```
fn moods(&mut self, moods: &Moods)
```

The lights of the dimmer of the room arrived, after `MoodLight.ask()`. Permission: [furni](permissions.md#furni).

| Field | What it is |
|---|---|
| `is_on: bool` | Whether it is on. |
| `chosen: u32` | The place of the one that was chosen last. |
| `all: Vec<Mood>` | The lights, in the order of their places. |

## Movement events

### moved

```
fn moved(&mut self, moved: &Moved)
```

You go to another tile: a step of yours, or something carries you.

| Field | What it is |
|---|---|
| `from: Tile` | The tile you leave. |
| `to: Tile` | The tile where you go. |
| `is_walking: bool` | Whether you walk. Otherwise something carries you, such as a roller, a wired or a teleport. |

### user_moved

```
fn user_moved(&mut self, moved: &UserMoved)
```

Somebody of the room, you included, goes to another tile: a step of theirs, or something carries them. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `from: Tile` | The tile they leave. |
| `to: Tile` | The tile where they go. |
| `is_walking: bool` | Whether they walk. Otherwise something carries them, such as a roller, a wired or a teleport. |

### user_arrived

```
fn user_arrived(&mut self, arrived: &UserArrived)
```

Somebody of the room, you included, stopped walking. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `tile: Tile` | The tile where they are. |

### user_posed

```
fn user_posed(&mut self, posed: &Posed)
```

Somebody of the room, you included, sat down, lay down or stood up. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `pose: Pose` | What their body does now. |
| `before: Pose` | What it did. |

## My_room events

### room_settings

```
fn room_settings(&mut self, settings: &RoomSettings)
```

The settings of your room arrived, after `MyRoom.ask_settings()`. Permission: [room_settings](permissions.md#room_settings).

It receives a [RoomSettings](things.md#roomsettings).

### room_rights

```
fn room_rights(&mut self, rights: &RoomRightsList)
```

Those with rights in your room arrived, after `MyRoom.ask_rights()`. Permission: [moderate](permissions.md#moderate).

| Field | What it is |
|---|---|
| `room: i32` | The number of the room. |
| `users: Vec<RightsHolder>` | All of them. |

### room_bans

```
fn room_bans(&mut self, bans: &RoomBans)
```

Those who are banned from your room arrived, after `MyRoom.ask_bans()`. Permission: [moderate](permissions.md#moderate).

| Field | What it is |
|---|---|
| `room: i32` | The number of the room. |
| `users: Vec<BannedUser>` | All of them. |

## Navigator events

### found_rooms

```
fn found_rooms(&mut self, found: &FoundRooms)
```

The rooms you asked for with `Navigator.ask(…)` arrived. Permission: [navigator](permissions.md#navigator).

| Field | What it is |
|---|---|
| `list: RoomList` | The tab where they are. |
| `look_in: LookIn` | Where the words were looked for. |
| `words: String` | The words you asked for. |
| `lists: Vec<FoundList>` | The rooms by their lists. |

| Method | What it does |
|---|---|
| `rooms() -> impl Iterator<Item = &FoundRoom>` | Every room, without its lists. |

### room_search

```
fn room_search(&mut self, search: &mut RoomSearch)
```

The navigator is about to look for rooms. `cancel()` stops it. Permission: [navigator](permissions.md#navigator).

| Field | What it is |
|---|---|
| `words: String` | What is written. It can be changed. |

### navigator_results

```
fn navigator_results(&mut self, results: &mut NavigatorResults)
```

The navigator has found the rooms the player looks for, and is about to show them. `cancel()` stops it. Permission: [navigator](permissions.md#navigator).

| Field | What it is |
|---|---|
| `words: String` | What was written. |
| `lists: Vec<FoundList>` | The rooms by their lists. Take out, order or change the ones you want. |

| Method | What it does |
|---|---|
| `keep(fits: impl FnMut(&FoundRoom) -> bool)` | Leaves only the rooms that fit: `results.keep(\|room\| room.users < 50);`. |

## Notifications events

### wardrobe

```
fn wardrobe(&mut self, wardrobe: &Wardrobe)
```

The wardrobe you asked for with `Looks.ask_wardrobe()` arrived. Permission: [look](permissions.md#look).

| Field | What it is |
|---|---|
| `looks: Vec<SavedLook>` | The looks it has. |

### notification

```
fn notification(&mut self, notification: &mut Notification)
```

A notification is about to be shown in the corner. `cancel()` stops it.

| Field | What it is |
|---|---|
| `kind: NotificationKind` | What it is about. |
| `text: String` | What it says. You can change it. |

### hotel_alert

```
fn hotel_alert(&mut self, alert: &mut HotelAlert)
```

An alert of the hotel is about to be shown. `cancel()` stops it.

| Field | What it is |
|---|---|
| `source: AlertSource` | Who sends it. |
| `text: String` | What it says. You can change it. |

### moderator_alert

```
fn moderator_alert(&mut self, alert: &mut ModeratorAlert)
```

Something a moderator says to you is about to be shown. It can be stopped, and not changed. `cancel()` stops it. Permission: [moderator_alerts](permissions.md#moderator_alerts).

| Field | What it is |
|---|---|
| `is_warning: bool` | Whether it is a warning. |
| `text: String` | What it says. |

### sound

```
fn sound(&mut self, play: &mut SoundPlay)
```

A sound of the client is about to play. `cancel()` stops it.

| Field | What it is |
|---|---|
| `sound: Sound` | Which one. Another one can take its place. |

### song_started

```
fn song_started(&mut self, song: &Song)
```

A song starts in the room.

It receives a [Song](things.md#song).

### collectible_looks

```
fn collectible_looks(&mut self, collectibles: &CollectibleLooks)
```

Your collectible looks arrived, after `Looks.ask_collectibles()`. Permission: [look](permissions.md#look).

| Field | What it is |
|---|---|
| `looks: Vec<CollectibleLook>` | The ones you have. |

### featured_looks

```
fn featured_looks(&mut self, featured: &FeaturedLooks)
```

The looks that are worn the most arrived, after `Looks.ask_featured()`.

| Field | What it is |
|---|---|
| `looks: Vec<Look>` | For both genders. `look.gender` says which one each is for. |

## Packets events

### packet_in

```
fn packet_in(&mut self, packet: &mut PacketIn)
```

One of the messages you name over it arrives: `#[packets(Incoming::Chat)]`. `cancel()` stops it. Permission: [packets](permissions.md#packets).

| Field | What it is |
|---|---|
| `name: Incoming` | Which one it is. |
| `body: Vec<u8>` | Its fields as they travel. |

| Method | What it does |
|---|---|
| `fields() -> Fields` | Its fields, to read them one by one. |
| `read() -> Option<T>` | Its first fields: `packet.read::<(i32, String)>()`. |
| `change(first: T)` | Changes its first fields and leaves the rest as it is. `packet.change((index, "hello".to_owned()))` |
| `write(fields: impl Write)` | Writes all of its fields again. |

### packet_out

```
fn packet_out(&mut self, packet: &mut PacketOut)
```

The client is about to send one of the messages you name over it: `#[packets(Outgoing::Dance)]`. `cancel()` stops it. Permission: [packets](permissions.md#packets).

| Field | What it is |
|---|---|
| `name: Outgoing` | Which one it is. |
| `body: Vec<u8>` | Its fields as they travel. |

| Method | What it does |
|---|---|
| `fields() -> Fields` | Its fields, to read them one by one. |
| `read() -> Option<T>` | Its first fields: `packet.read::<(i32, String)>()`. |
| `change(first: T)` | Changes its first fields and leaves the rest as it is. `packet.change((index, "hello".to_owned()))` |
| `write(fields: impl Write)` | Writes all of its fields again. |

## Pets events

### pet_care

```
fn pet_care(&mut self, care: &PetCare)
```

How a pet is arrived, after `pet.ask_care()`.

| Field | What it is |
|---|---|
| `id: i32` | The number of the pet. |
| `name: String` | Its name. |
| `owner: i32` | The account number of its owner. |
| `owner_name: String` | The name of its owner. |
| `level: u32` | Its level. |
| `most_level: u32` | The highest level it can have. |
| `experience: u32` | Its experience. |
| `next_level: u32` | The experience of its next level. |
| `energy: u32` | Its energy. |
| `most_energy: u32` | The most energy it can have. |
| `nutrition: u32` | How well fed it is. |
| `most_nutrition: u32` | The best fed it can be. |
| `scratches: u32` | How many scratches it has received. |
| `days: u32` | How many days old it is. |

| Method | What it does | Permission |
|---|---|---|
| `scratch()` | Scratches it. You can only do it some times each day. | [interact](permissions.md#interact) |

### pet_orders

```
fn pet_orders(&mut self, orders: &PetOrders)
```

The orders of a pet arrived, after `pet.ask_orders()`.

| Field | What it is |
|---|---|
| `id: i32` | The number of the pet. |
| `known: Vec<PetOrder>` | The ones it already obeys. |
| `to_learn: Vec<PetOrder>` | The ones it will learn with more level. |

## Pointer events

### click

```
fn click(&mut self, click: &mut Click)
```

You clicked something, and nothing happened yet. `cancel()` stops it. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `target: Target` | What is under the pointer. |
| `tile: Option<Tile>` | The tile under the pointer, even when something is over it. |
| `held: Held` | The keys that are held. |

### double_click

```
fn double_click(&mut self, click: &mut DoubleClick)
```

You clicked something twice, and nothing happened yet for the second time. `cancel()` stops it. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `target: Target` | What is under the pointer. |
| `tile: Option<Tile>` | The tile under the pointer, even when something is over it. |
| `held: Held` | The keys that are held. |

### right_click

```
fn right_click(&mut self, click: &mut RightClick)
```

You clicked something with the right button, and nothing happened yet. `cancel()` stops it. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `target: Target` | What is under the pointer. |
| `tile: Option<Tile>` | The tile under the pointer, even when something is over it. |
| `held: Held` | The keys that are held. |

### hover

```
fn hover(&mut self, hover: &Hover)
```

The pointer is over something else. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `target: Target` | What is under the pointer now. |

### key_pressed

```
fn key_pressed(&mut self, press: &mut KeyPress)
```

A key goes down. While you write, only the ones that write nothing, such as F6 or Ctrl and a letter. `cancel()` stops it.

| Field | What it is |
|---|---|
| `key: Key` | The key. |
| `held: Held` | The keys that are held with it. |

| Method | What it does |
|---|---|
| `shortcut() -> Option<Shortcut>` | The key with what is held, to compare it with one the player chose. Nothing when more than one thing is held. |

### key_released

```
fn key_released(&mut self, release: &KeyRelease)
```

A key goes up. Only for the keys that `key_pressed` tells.

| Field | What it is |
|---|---|
| `key: Key` | The key. |

## Progress events

### achievements

```
fn achievements(&mut self, achievements: &Achievements)
```

Your achievements arrived, after `Progress.ask_achievements()`. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `all: Vec<Achievement>` | Every one of them. |

### quests

```
fn quests(&mut self, quests: &Quests)
```

The quests arrived, after `Progress.ask_quests()`. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `all: Vec<Quest>` | Every one of them. |

### daily_tasks

```
fn daily_tasks(&mut self, tasks: &DailyTasks)
```

The daily tasks arrived, after `Progress.ask_daily_tasks()`. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `all: Vec<DailyTask>` | Every one of them. |

### achievement_unlocked

```
fn achievement_unlocked(&mut self, unlocked: &AchievementUnlocked)
```

You have reached a level of an achievement. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `name: String` | The name of its badge. |
| `badge: String` | The code of its badge. |
| `level: i32` | The level you have reached. |
| `points: i32` | The points it gives. |

### quest_advanced

```
fn quest_advanced(&mut self, advanced: &QuestAdvanced)
```

You have done something of a quest. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `quest: Quest` | The quest, as it is now. |

### quest_completed

```
fn quest_completed(&mut self, completed: &QuestCompleted)
```

You have finished a quest. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `quest: Quest` | The quest. |

### task_advanced

```
fn task_advanced(&mut self, advanced: &TaskAdvanced)
```

You have done something of a daily task. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `task: DailyTask` | The task, as it is now. |

### track_advanced

```
fn track_advanced(&mut self, advanced: &TrackAdvanced)
```

You have more points in a track of prizes. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `track: String` | The code of the track. |
| `points: i32` | The points you have now. |

### prize_won

```
fn prize_won(&mut self, won: &PrizeWon)
```

You have won something in the calendar, the recycler or making things. Permission: [progress](permissions.md#progress).

| Field | What it is |
|---|---|
| `from: PrizeSource` | Where it comes from. |
| `prize: String` | The class or the code of what it is, when the hotel says it. |

## Quiz events

### quiz_asked

```
fn quiz_asked(&mut self, question: &QuizAsked)
```

Somebody asks the whole room a question.

| Field | What it is |
|---|---|
| `question: String` | The question. |
| `seconds: u32` | How many seconds there are to answer. |

| Method | What it does | Permission |
|---|---|---|
| `vote(vote: Vote)` | Answers it, once. | [interact](permissions.md#interact) |

### quiz_voted

```
fn quiz_voted(&mut self, vote: &QuizVoted)
```

Somebody of the room answered the question. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `vote: Vote` | What they answered. |
| `likes: u32` | How many like it until now. |
| `dislikes: u32` | How many do not. |

### quiz_finished

```
fn quiz_finished(&mut self, result: &QuizFinished)
```

The question of the room is over.

| Field | What it is |
|---|---|
| `likes: u32` | How many like it. |
| `dislikes: u32` | How many do not. |

### poll_offered

```
fn poll_offered(&mut self, poll: &mut PollOffer)
```

The hotel is about to ask whether you want to answer a poll. `cancel()` stops it.

| Field | What it is |
|---|---|
| `title: String` | Its title. |
| `summary: String` | What it is about. |

## Room events

### walk

```
fn walk(&mut self, step: &mut Walk)
```

You are about to walk to a tile. `cancel()` stops it.

| Field | What it is |
|---|---|
| `tile: Tile` | The tile you will go to. You can change it. |

### turn

```
fn turn(&mut self, turn: &mut Turn)
```

You are about to turn to look at somebody, or because you dragged your avatar. `cancel()` stops it.

| Field | What it is |
|---|---|
| `tile: Tile` | The tile you will look at. You can change it. |

### arrived

```
fn arrived(&mut self, arrived: &Arrived)
```

You stopped walking.

| Field | What it is |
|---|---|
| `tile: Tile` | The tile where you are. |

### enter_room

```
fn enter_room(&mut self, enter: &mut EnterRoom)
```

You are about to go to a room. `cancel()` stops it. Permission: [travel](permissions.md#travel).

| Field | What it is |
|---|---|
| `id: i32` | The number of the room. You can change it. |

### room_entered

```
fn room_entered(&mut self, entered: &RoomEntered)
```

You entered a room and its name is known. A plugin that starts while you are in one is told of it too, with `entered.was_here`.

| Field | What it is |
|---|---|
| `room: RoomInfo` | The room, with its name. |
| `was_here: bool` | Whether you were already in it when the plugin started. When you really enter it is `false`. |

### room_left

```
fn room_left(&mut self, left: &RoomLeft)
```

You left the room.

| Field | What it is |
|---|---|
| `id: i32` | The number of the room. |

### room_change

```
fn room_change(&mut self, change: &mut RoomChange)
```

The room is about to change its floor, its walls, its shape or its settings. `cancel()` stops it.

| Field | What it is |
|---|---|
| `part: RoomPart` | What changes. |

## Started events

### started

```
fn started(&mut self, started: &Started)
```

The plugin has just started and has its settings.

| Field | What it is |
|---|---|
| `is_first: bool` | Whether it had never saved its settings. |

### settings_changed

```
fn settings_changed(&mut self, changed: &SettingsChanged)
```

Your settings are ready, or one of them has just changed: the place to make the client do what they say.  It runs once when the plugin starts, and again after a window, a command, a key or an event changes a field that is saved.

## Texts events

### text_shown

```
fn text_shown(&mut self, text: &mut ShownText)
```

A text that somebody wrote is about to be read: a bubble, a note, a motto, a forum… Choose which words of it can be clicked.  It comes once for each text, and again after you change something in a window of the plugin. `cancel()` stops it. Permission: [chat](permissions.md#chat).

| Field | What it is |
|---|---|
| `text: String` | The text as it is seen, without its marks for colours or bold letters. |
| `place: TextPlace` | Where it is. |
| `name: String` | The name of who wrote it. It is empty when it is not known, as in a note. |
| `user_id: Option<i32>` | The number of who wrote it, when it is a user and it is known. |
| `is_mine: bool` | Whether you wrote it. |
| `clickable: Vec<ClickableWords>` | The words of it that can be clicked. `text.make_clickable(…)` adds some. |

| Method | What it does |
|---|---|
| `ShownText::said(name: &str, text: &str) -> Self` | The text of a bubble, for the tests of a plugin. |
| `words() -> Vec<(Range<usize>, String)>` | Each word of the text and where it is, to give it to `make_clickable`. Spaces and line breaks part them. |
| `make_clickable(part: Range<usize>, look: WordLook) -> &mut ClickableWords` | Lets the player click a part of the text, which wakes the event `words_clicked`. It is lit while the pointer is over it. It gives the words back to add a colour or a tip: `text.make_clickable(at, look).tip("Copies it")`. |

### message_shown

```
fn message_shown(&mut self, message: &mut ShownText)
```

A private message is about to be read. It is as `text_shown`, with another permission. `cancel()` stops it. Permission: [messages](permissions.md#messages).

| Field | What it is |
|---|---|
| `text: String` | The text as it is seen, without its marks for colours or bold letters. |
| `place: TextPlace` | Where it is. |
| `name: String` | The name of who wrote it. It is empty when it is not known, as in a note. |
| `user_id: Option<i32>` | The number of who wrote it, when it is a user and it is known. |
| `is_mine: bool` | Whether you wrote it. |
| `clickable: Vec<ClickableWords>` | The words of it that can be clicked. `text.make_clickable(…)` adds some. |

| Method | What it does |
|---|---|
| `ShownText::said(name: &str, text: &str) -> Self` | The text of a bubble, for the tests of a plugin. |
| `words() -> Vec<(Range<usize>, String)>` | Each word of the text and where it is, to give it to `make_clickable`. Spaces and line breaks part them. |
| `make_clickable(part: Range<usize>, look: WordLook) -> &mut ClickableWords` | Lets the player click a part of the text, which wakes the event `words_clicked`. It is lit while the pointer is over it. It gives the words back to add a colour or a tip: `text.make_clickable(at, look).tip("Copies it")`. |

### words_clicked

```
fn words_clicked(&mut self, click: &WordsClicked)
```

You clicked words that this plugin made clickable in `text_shown` or in `message_shown`.

| Field | What it is |
|---|---|
| `words: String` | The words. |
| `start: usize` | The byte of the text where they start. |
| `text: String` | The whole text where they are. |
| `place: TextPlace` | Where that text is. |
| `name: String` | The name of who wrote it. It is empty when it is not known, as in a note. |
| `user_id: Option<i32>` | The number of who wrote it, when it is a user and it is known. |
| `is_mine: bool` | Whether you wrote it. |
| `held: Held` | The keys that are held. |

## Users events

### user_entered

```
fn user_entered(&mut self, user: &User)
```

Somebody entered the room. Those who were there before you do not enter: `Users.all()` has them. Permission: [users](permissions.md#users).

It receives a [User](things.md#user).

### user_left

```
fn user_left(&mut self, user: &User)
```

Somebody left the room. Permission: [users](permissions.md#users).

It receives a [User](things.md#user).

### user_changed

```
fn user_changed(&mut self, change: &UserChange)
```

Somebody of the room, you included, changed their look, their motto or their points. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | How they are now. |
| `before: User` | How they were. |

| Method | What it does |
|---|---|
| `is_look() -> bool` | Whether the look is another one. |
| `is_motto() -> bool` | Whether the motto is another one. |

### user_renamed

```
fn user_renamed(&mut self, renamed: &Renamed)
```

Somebody of the room has another name. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who, with the new name. |
| `before: String` | The name they had. |

### user_danced

```
fn user_danced(&mut self, danced: &Danced)
```

Somebody of the room started to dance, or stopped. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `dance: Dance` | What they dance now, or `Dance::Stop`. |

### user_expressed

```
fn user_expressed(&mut self, expressed: &Expressed)
```

Somebody of the room, you included, waves, laughs or makes another gesture. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `expression: Expression` | The gesture. |

### user_signed

```
fn user_signed(&mut self, signed: &Signed)
```

Somebody of the room, you included, holds a sign up. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `sign: Sign` | The sign. |

### user_effect

```
fn user_effect(&mut self, change: &EffectChange)
```

Somebody of the room, you included, has another effect on. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `effect: Option<Effect>` | The effect they have on now, or nothing. |

### doorbell

```
fn doorbell(&mut self, bell: &mut Doorbell)
```

Somebody rings at the door of a room where you can let them in, before the client shows it. `cancel()` stops it. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `name: String` | The name of who rings. |

| Method | What it does | Permission |
|---|---|---|
| `let_in()` | Lets them in. | [moderate](permissions.md#moderate) |
| `refuse()` | Does not let them in. | [moderate](permissions.md#moderate) |

### user_typing

```
fn user_typing(&mut self, typing: &UserTyping)
```

Somebody of the room started to write, or stopped. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `is_typing: bool` | Whether they are writing now. |

### user_away

```
fn user_away(&mut self, away: &UserAway)
```

Somebody of the room fell asleep, or came back. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `is_away: bool` | Whether they are asleep now. |

### user_hand_item

```
fn user_hand_item(&mut self, change: &HandItemChange)
```

Somebody of the room has something else in the hand. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who. |
| `item: Option<HandItem>` | What they hold now, or nothing. |

### user_respected

```
fn user_respected(&mut self, respected: &Respected)
```

Somebody of the room received respect. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `user: User` | Who received it. |
| `total: u32` | How many they have received in their life. |

### badges

```
fn badges(&mut self, badges: &Badges)
```

The badges somebody wears arrived: you asked for them, or they have just changed them. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `badges: Vec<String>` | The codes of the badges, in order. |

### profile

```
fn profile(&mut self, profile: &Profile)
```

A profile you asked for with `ask_profile` arrived. Permission: [users](permissions.md#users).

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |
| `motto: String` | Their motto. |
| `figure: String` | The code of their look. |
| `created: String` | The day they came to the hotel, as the hotel writes it. |
| `achievement_points: u32` | The points of their achievements. |
| `friends: u32` | How many friends they have. |
| `is_friend: bool` | Whether they are a friend of yours. |
| `is_asked: bool` | Whether you have asked them to be friends. |
| `is_online: Option<bool>` | Whether they are in the hotel. It is none when they hide it. |
| `seconds_away: Option<u32>` | The seconds since they were here, when they show it. |
| `groups: Vec<GroupEntry>` | Their groups. |
| `level: u32` | Their level. |
| `star_gems: u32` | Their star gems. |
| `badges: u32` | How many badges they have. |
| `is_hidden: bool` | Whether they hide their profile. |

### wear

```
fn wear(&mut self, wear: &mut Wear)
```

You are about to change your look. `cancel()` stops it. Permission: [look](permissions.md#look).

| Field | What it is |
|---|---|
| `look: Look` | The look you put on. You can change it. |

## Web events

### web_page

```
fn web_page(&mut self, page: &WebPage)
```

A page you asked for with `Web.ask(…)` or `Web.send(…)` has answered. Permission: [web](permissions.md#web).

| Field | What it is |
|---|---|
| `address: String` | The address, as you wrote it. |
| `answer: Answer` | What it answered. |

| Method | What it does |
|---|---|
| `text() -> Option<String>` | Its text, when it worked. |
| `json() -> Option<T>` | Its data, when it worked and it is JSON as expected: `let prices: Option<Vec<i32>> = page.json();`. |

### web_reply

```
fn web_reply(&mut self, reply: &WebReply)
```

A request you sent with `Web.request(…)` has answered, also when its page said no. Permission: [web](permissions.md#web).

| Field | What it is |
|---|---|
| `address: String` | The address, as you wrote it. |
| `tag: String` | The tag of the request. |
| `status: u16` | The number the page answered with: 200 when it worked, 404 when it does not exist, 429 when it is asked too often. It is 0 when nothing answered, and `failure` says why. |
| `body: Vec<u8>` | What it sent. |
| `headers: Vec<(String, String)>` | Its headers that a plugin may read, with the name in lower case: `content-type`, `retry-after`, `x-ratelimit-…`, `etag`, `last-modified` and `location`. |
| `failure: Option<String>` | Why nothing answered, or why the client did not send it. |

| Method | What it does |
|---|---|
| `is_fine() -> bool` | Whether it worked: a number from 200 to 299. |
| `text() -> String` | Its text. |
| `json() -> Option<T>` | Its data, when it is JSON as expected: `let message: Option<Message> = reply.json();`. It is read also when the page said no, since many explain why in JSON. |
| `header(name: &str) -> Option<&str>` | One of its headers, whatever the case of the name: `reply.header("Retry-After")`. |

## Windows events

### page_opening

```
fn page_opening(&mut self, window: &mut Opening)
```

A window of the client is about to open. The settings always open. `cancel()` stops it.

| Field | What it is |
|---|---|
| `page: Page` | Which one. |

### page_opened

```
fn page_opened(&mut self, window: &Opened)
```

A window of the client has opened.

| Field | What it is |
|---|---|
| `page: Page` | Which one. |

### page_closed

```
fn page_closed(&mut self, window: &Closed)
```

A window of the client has closed.

| Field | What it is |
|---|---|
| `page: Page` | Which one. |

### answered

```
fn answered(&mut self, answer: &Answered)
```

The user answered what you asked with `Windows.confirm` or `Windows.ask`.

| Field | What it is |
|---|---|
| `question: String` | What they were asked. |
| `is_yes: bool` | Whether they said yes. |
| `text: String` | What they wrote, when they were asked for a text. |

| Method | What it does |
|---|---|
| `is_yes_to(question: &str) -> bool` | Whether they said yes to this question: `if answer.is_yes_to("Forget the notes?") { … }`. |

### floor_plan

```
fn floor_plan(&mut self, change: &FloorPlanChange)
```

What is drawn in the editor of the floor changed: once when it opens, and once for each stroke of the player.

| Field | What it is |
|---|---|
| `plan: FloorPlan` | What is drawn now. |
| `why: FloorChange` | Why it changed. |

## Wired events

### wired_value

```
fn wired_value(&mut self, change: &WiredValueChange)
```

A value of the wired of a user, a furni or the room changed, among those the client is told of.

| Field | What it is |
|---|---|
| `owner: WiredOwner` | Whose it is. |
| `now: Option<WiredValue>` | What it is worth now. It is none when it was taken away. |
| `before: Option<WiredValue>` | What it was worth. It is none when it was not there. |

| Method | What it does |
|---|---|
| `name() -> &str` | The name of the variable. |

### wired_values

```
fn wired_values(&mut self, values: &WiredValues)
```

The values you asked for with `ask_wired_values()` or `Wired.ask_values(…)` arrived.

| Field | What it is |
|---|---|
| `owner: WiredOwner` | Whose they are. |
| `values: Vec<WiredValue>` | Each one of them. |

| Method | What it does |
|---|---|
| `named(name: &str) -> Option<i64>` | What a variable is worth, by its name. |

### wired_variables

```
fn wired_variables(&mut self, variables: &WiredVariables)
```

The variables you asked for with `Wired.ask_variables()` arrived.

| Field | What it is |
|---|---|
| `variables: Vec<WiredVariable>` | Each one of them. |

### wired_box

```
fn wired_box(&mut self, answer: &WiredAnswer)
```

A box of the wired that you asked for with `Wired.ask_box(…)`, or that you set up with `Wired.set_up(…)`.

It receives a [WiredAnswer](things.md#wiredanswer).

### wired_load

```
fn wired_load(&mut self, load: &WiredLoad)
```

The work of the wired of the room that you asked for with `Wired.ask_load()` arrived.

| Field | What it is |
|---|---|
| `cost: f64` | The work they are now. |
| `most_cost: f64` | The work they can be. Over it, the hotel leaves some undone. |
| `is_heavy: bool` | Whether the hotel says that the room is heavy. |
| `furni: u32` | The furni on the floor. |
| `most_furni: u32` | How many there can be. |
| `wall_furni: u32` | The furni on the walls. |
| `most_wall_furni: u32` | How many there can be. |
| `furni_variables: u32` | The variables of furni that are kept when nobody is in the room. |
| `most_furni_variables: u32` | How many there can be. |
| `user_variables: u32` | The variables of users that are kept. |
| `most_user_variables: u32` | How many there can be. |
| `room_variables: u32` | The variables of the room that are kept. |
| `most_room_variables: u32` | How many there can be. |

### wired_errors

```
fn wired_errors(&mut self, errors: &WiredErrors)
```

What has failed in the wired, that you asked for with `Wired.ask_errors()`, arrived.

| Field | What it is |
|---|---|
| `errors: Vec<WiredError>` | Each kind of failure. |

## Inside the events

### Answer

What a page answered.

| One of | What it is |
|---|---|
| `Fine(Vec<u8>)` | It worked, and this is what it sent. |
| `Refused(u16)` | The page said no, with this number: 404 when it does not exist. |
| `Failed(String)` | It was not possible to ask, and why. |

### ClickableWords

Some words of a text that can be clicked.

| Field | What it is |
|---|---|
| `start: usize` | The byte of the text where they start. |
| `end: usize` | The byte of the text after them. |
| `look: WordLook` | How they look. |
| `color: Option<Color>` | Another colour for their line and their light. |
| `tip: String` | What is said while the pointer is over them. Nothing is shown when it is empty. |

| Method | What it does |
|---|---|
| `color(color: Color) -> &mut Self` | Gives another colour to their line and their light. |
| `tip(tip: impl ToString) -> &mut Self` | Says something while the pointer is over them. |

### CollectibleLook

A collectible look of yours, which is worn whole.

| Field | What it is |
|---|---|
| `id: String` | What it is called in the hotel, for `Looks.wear_collectible(&found.id)`. |
| `look: Look` | The look. |

### GroupMember

Somebody of a group.

| Field | What it is |
|---|---|
| `id: i32` | The number of their account. |
| `name: String` | Their name. |
| `figure: String` | The code of their look. |
| `role: GroupRole` | What they are in the group. |
| `since: String` | The day they entered, as the hotel writes it. |

### SavedLook

A look saved in the wardrobe.

| Field | What it is |
|---|---|
| `place: u32` | Its place, from 1 to 10. |
| `look: Look` | The look. |

### WiredError

Something that has failed in the wired of the room.

| Field | What it is |
|---|---|
| `name: String` | What the hotel calls it. |
| `category: String` | What kind of failure it is. |
| `times: u32` | How many times. |
| `ago: Option<Duration>` | How long ago the last one was. Nothing when it has not happened. |
