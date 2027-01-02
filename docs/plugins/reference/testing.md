# The pretend client

This page is written from the code. Do not change it by hand.

What a test of a plugin uses: `use plugins::testing::Client;`.

## Client

A pretend client with a plugin in it. You are in a room, alone and with nothing. Describe the rest with `is_here`, `has_furni`, `has_friend`, `has`…, make things happen with `walk`, `says`, `enters`, `command`, `press`…, and ask what the plugin did with `did`.

| Method | What it does |
|---|---|
| `has_no_ai()` | The player has not chosen an AI: `Ai.is_ready()` says so. In a test there is one until this is said. |
| `has_model(name: &str)` | A service the player has connected has this model. The first one is the one they use in general. |
| `ai_hears() -> Talk` | What the plugin has said to the AI, while it waits for its answer. |
| `ai_uses(tool: &str, given: &str) -> Result<String, String>` | The AI uses a tool, with its arguments in JSON, and this is what it is told: `client.ai_uses("count_furni", r#"{"name": "Chair"}"#)`. # Errors When the tool says no, or what it was given is not what it asks for. # Panics When the talk does not have it, or it never finishes. |
| `ai_says(text: &str)` | The AI answers this, and the event `ai_reply` hears it. |
| `ai_fails(why: &str)` | The AI cannot answer, and why. |
| `room_has_box(wired: WiredBox)` | A furni of the room is this box of the wired: `Wired.ask_box(…)` reads it and `Wired.set_up(…)` changes it. |
| `box_of(furni: impl Into<FurniId>) -> Option<WiredBox>` | How a box of the wired is now. |
| `room_obeys()` | From now on the room does what is asked of its furni, as the hotel does with somebody who has rights: they are moved, raised with a stacking tile, used, painted when their code has `recolorable`, placed and picked up. Until this is said they stay as they are, and `client.did(…)` says what was asked. |
| `hotel_speaks(language: &str)` | The hotel is in another language from now on, such as `es`: what the plugin shows is translated with its `texts/es.json`. |
| `shop_has(offer: crate::api::PluginOffer)` | A plugin in the shop of plugins of the pretend client: `client.shop_has(PluginOffer { … })`. |
| `shop_not_ready()` | The shop of plugins is still loading: `client.shop_not_ready()`. |
| `Client::with(plugin: P) -> Self` | Opens the pretend client with a plugin that has these settings. |
| `plugin() -> &P` | The plugin as it is now: `client.plugin().stand_still`. |
| `happens(what: E) -> E` | Tells the plugin that something happens, and gives it back as the plugin leaves it. `walk`, `says`, `enters` and others are shorter for what is usual. |
| `wait(time: Duration)` | Lets time pass: what waits with `#[every]`, `Clock.after` or a `Timer` runs when its moment comes, and what is on the screen is drawn again and again, as in the real client. What is under `#[every]` has already run once when the plugin started, as in the real client. |
| `restart()` | Closes the client and opens it again: only what is saved remains. |
| `when(question: impl FnOnce() -> R, answer: R)` | Says what a question of the plugin to the client answers from now on: `client.when(\|\| Purse.credits(), 50)`. Most have an answer already: the users, the friends, the inventory, the clock… |
| `did(order: impl FnOnce() -> R) -> bool` | Whether the plugin did this, written as the plugin writes it: `client.did(\|\| Me.walk((4, 7)))`. When the test fails there, it shows what the plugin did. |
| `done() -> Vec<String>` | Everything the plugin did until now, in order. |
| `logged() -> Vec<String>` | What the plugin wrote with `log!`. |
| `forget()` | Forgets what the plugin did until now, to look only at what comes next. |
| `question() -> Option<String>` | The question that waits for the user, if there is one. |
| `say_yes()` | The user says yes to the question that is open, with what was already written in it. |
| `reply(text: &str)` | The user writes this in the question that is open, and accepts. |
| `say_no()` | The user says no to the question that is open. |
| `page_answers(address: &str, text: &str)` | A page the plugin asked for answers this: `client.page_answers("https://example.com/prices", "[1, 2]")`. |
| `page_refuses(address: &str, number: u16)` | A page the plugin asked for says no, with a number: 404 when it does not exist. |
| `page_fails(address: &str)` | A page the plugin asked for never answers, as when there is no internet. |
| `page_replies(address: &str, reply: WebReply)` | A request the plugin sent with `Web.request` answers this: `client.page_replies("https://example.com/a", reply)`. |
| `page_replies_json(address: &str, status: u16, json: &str)` | A request the plugin sent answers with a number and a text of JSON: `client.page_replies_json(address, 429, "{}")`. |
| `is_here(who: impl Into<User>) -> User` | Somebody who is in the room since before you: only their name, or a whole `User`. The same name is always the same person. |
| `has_friend(name: &str) -> Friend` | A friend who is in the hotel now. |
| `has_friend_request(name: &str) -> FriendRequest` | Somebody who has asked to be your friend. |
| `builders_lend(class: &str)` | The Builders Club lends this furni in the room. |
| `has_furni(class: &str) -> OwnedFurni` | A furni in your inventory, by the name of its kind: `throne`. |
| `room_has(class: &str) -> Furni` | A furni of the floor of the room, by the name of its kind: `throne`. Each one is on a tile of its own. |
| `room_has_bot(name: &str) -> Bot` | A bot of the room. |
| `room_has_pet(name: &str) -> Pet` | A pet of the room. |
| `has_badge(code: &str)` | A badge of yours, by its code. |
| `has(amount: i32, currency: Currency)` | The money you have: `client.has(50, Currency::Credits)`. |
| `is_in_the_club(club: Club)` | You are of the club, which has more dances and gestures: `client.is_in_the_club(Club::Vip)`. |
| `user(name: &str) -> User` | Somebody of the room as they are now, by their name. |
| `room_is_mine()` | The room is yours from now on. |
| `change_room(change: impl FnOnce(&mut RoomInfo))` | Changes what is known of the room: `client.change_room(\|room\| room.name = "The cave".into())`. |
| `change_user(name: &str, change: impl FnOnce(&mut User)) -> User` | Changes what is known of somebody of the room, or of you: `client.change_user("Pip", \|user\| user.is_friend = true)`. |
| `change_furni(id: impl Into<FurniId>, change: impl FnOnce(&mut Furni))` | Changes how a furni of the room is: `client.change_furni(lamp.id, \|lamp\| lamp.state = 1)`. The plugin is not told, as with what was already so when it began. |
| `me() -> User` | You, as you are now. |
| `copies(text: &str)` | The user has copied this text, which a click in a window of the plugin can read with `Clipboard.read()`. |
| `written() -> String` | What is written in the chat box. |
| `walk(tile: impl Into<Tile>) -> Walk` | You are about to walk to a tile: `client.walk((4, 5))`. |
| `click(on: impl Thing) -> Click` | You click on a user, a bot, a pet or a furni, by its name. If the plugin lets it, it is selected and the panels about it open. |
| `click_tile(tile: impl Into<Tile>) -> Click` | You click on a tile of the floor. If the plugin lets it, nobody is selected any more and you are about to walk there. |
| `use_furni(class: &str) -> UseFurni` | You are about to use a furni of the room, by the name of its kind. |
| `furni_moves(furni: Furni)` | A furni of the room is in another place or looks somewhere else, and the plugin is told. Give it back with what changed: `let mut lamp = client.room_has("lamp"); lamp.height = 2.0; client.furni_moves(lamp);`. |
| `furni_appears(class: &str) -> Furni` | A furni appears in the room. |
| `furni_changes(class: &str, state: i32)` | A furni of the room changes its state. |
| `enter_room(name: &str) -> EnterRoom` | You are about to go to another room. If the plugin lets it, you leave this one and enter that one, where there is nobody. The same name is always the same room, and the one you begin in is "Test room". |
| `enters(who: impl Into<User>) -> User` | Somebody enters the room: only their name, or a whole `User`. |
| `leaves(name: &str)` | Somebody leaves the room. |
| `says(name: &str, text: &str) -> Line` | Somebody says something in the room. They are there from then on, if they were not. |
| `shouts(name: &str, text: &str) -> Line` | Somebody shouts something in the room. |
| `whispers(name: &str, text: &str) -> Line` | Somebody whispers something to you. |
| `reads(text: ShownText) -> ShownText` | Somebody is about to read a text, and it is given back as the plugin leaves it: `client.reads(ShownText::said("Pip", "hi"))`. With `TextPlace::PrivateMessage` it goes to `message_shown`. |
| `clicks_words(text: &str, words: &str)` | Pip says something in the room and you click these words of it: `client.clicks_words("say :sit", ":sit")`. It fails when the plugin has not made them clickable. |
| `clicks_words_with(text: ShownText, words: &str, held: Held)` | You click these words of any text while some keys are held. |
| `say(text: &str) -> Speech` | You are about to say something in the room. If the plugin lets it, everybody hears it. For the commands of the plugin use `command`. |
| `dances(name: &str, dance: Dance)` | Somebody of the room starts to dance, or stops with `Dance::Stop`. |
| `comes_online(name: &str)` | A friend comes to the hotel. |
| `goes_offline(name: &str)` | A friend leaves the hotel. |
| `writes(name: &str, text: &str) -> PrivateMessage` | A friend sends you a private message. |
| `write_to(name: &str, text: &str) -> PrivateMessage` | You are about to send a private message to a friend. |
| `earns(amount: i32, currency: Currency)` | You gain money, or spend it with a negative amount. |
| `open_page(page: Page) -> bool` | The user opens a window of the client, such as `Page::Inventory`, and it says whether the plugin lets it. |
| `draw_floor(draw: impl FnOnce(&mut FloorPlan))` | The user draws a stroke in the editor of the floor, which opens if it was closed: `client.draw_floor(\|plan\| plan.set_height((3, 4), 2))`. |
| `close_page(page: Page)` | The user closes a window of the client. |
| `command(line: &str)` | Writes a command of the plugin in the chat box, with what goes after it: `client.command("clone Pip")`. |
| `commands() -> Vec<String>` | The commands of the plugin, with what is written after each one and what it does: `:timer <minutes>  Counts down.` |
| `press(key: Key)` | Presses a key, for a `#[key]` of the plugin or for its `key_pressed`: `client.press(Key::F6)`. |
| `press_with(modifier: Modifier, key: Key)` | Presses a key of the plugin while another one is held: `client.press_with(Modifier::Ctrl, Key::F6)`. |
| `menu_of(target: impl Thing) -> Vec<String>` | What the plugin adds now to the menu of a user, a bot, a pet or a furni, by its name. |
| `choose(label: &str, target: impl Thing)` | Clicks on something the plugin adds to a menu: `client.choose("Copy the look", "Pip")`. |
| `click_icon(tip: &str)` | Clicks on an icon of the plugin in the bottom bar, by its text. |
| `count_over(tip: &str) -> u32` | The number over an icon of the plugin in the bottom bar. |
| `is_active(tip: &str) -> bool` | Whether an icon of the plugin in the bottom bar is lit, because of its `active = …`. |
| `drawn() -> Vec<Mark>` | What the plugin draws over the room now. |
| `over_the_room() -> String` | What the plugin draws over the room now, one mark in each line, to print it. |
| `draws(wanted: &str) -> bool` | Whether the plugin writes this text over the room now. |
| `open(view: Opener) -> Window` | Opens a window of the plugin, or a page or a panel, by its constant: `client.open(Butler::PANEL)`. It is drawn at once. |
| `open_on(view: Opener, target: impl Thing) -> Window` | Selects a user or a furni, by its name, and gives the panel of the plugin about it. |
| `is_open(view: Opener) -> bool` | Whether a window of the plugin is open. |
| `close(view: Opener)` | Closes a window of the plugin, as the user does. |
| `walks(name: &str, tile: impl Into<Tile>)` | Somebody of the room, or you with your name, walks to a tile and stops there. |
| `poses(name: &str, pose: Pose)` | Somebody of the room sits down, lies down or stands up: `client.poses("Pip", Pose::Sit)`. |
| `holds_sign(name: &str, sign: Sign)` | Somebody of the room holds a sign up. |
| `expresses(name: &str, expression: Expression)` | Somebody of the room makes a gesture. |
| `rings(name: &str) -> Doorbell` | Somebody rings at the door of your room. |
| `wired_value(owner: impl Into<WiredOwner>, name: &str, value: i64)` | A variable of the wired is worth this for a user, a furni or `WiredOwner::Room` from now on, and the plugin is told when it was worth something else. |

## Window

A window of the plugin that is open. Its things are named by what the user reads beside them, a field without a label by its placeholder, a row that is clicked whole by its first text, and those of a view written in HTML by their `id`. When there are several with the same name, `row` says which one.

| Method | What it does |
|---|---|
| `row(text: &str) -> Window` | Only the row where this is read, to use what is in it: `window.row("Pip").click("Remove")`. A row is what a `ui.row`, a `ui.column`, a `ui.group` or a line of a `ui.grid` has inside. |
| `toggle(label: &str) -> &mut Self` | Turns a switch on or off. |
| `click(label: &str) -> &mut Self` | Clicks on a button, a link, a picture, the title of a `ui.fold`, or the title of a column or a row of a table. If it asks first, `client.say_yes()` goes on. |
| `write(label: &str, text: &str) -> &mut Self` | Writes a text in a field, instead of the one it has. |
| `submit(label: &str) -> &mut Self` | Presses Enter in a field, for what asks `.submitted()`. |
| `click_slot(number: u32) -> &mut Self` | Clicks a slot, by its number. |
| `right_click_slot(number: u32) -> &mut Self` | Clicks a slot with the right button, by its number. |
| `right_click(text: &str) -> &mut Self` | Clicks with the right button where this is read, for what asks `ui.right_clicked()`. |
| `move_row(text: &str, to: u32) -> &mut Self` | Drags the row of a `ui.sortable` where this is read to another place, where the first one is 0. |
| `wear(garment: Garment) -> &mut Self` | Puts a garment on in `ui.garments(…)`, or changes its colours in `ui.garment_colors(…)`. |
| `press(shortcut: impl Into<Shortcut>) -> &mut Self` | Presses a key with the pointer over the window, for what asks `ui.key(…)`. |
| `drop_on_slot(number: u32, what: Carried) -> &mut Self` | Leaves something on a slot, as if it went with the pointer. |
| `move_slot(from: u32, to: u32) -> &mut Self` | Drags a slot to another one, by their numbers. |
| `pull_slot(number: u32) -> &mut Self` | Drags a slot out of the view, by its number. |
| `on_canvas(name: &str) -> Window` | Only this canvas, when there are several: by its `id` in a view written in HTML, or by its tip. |
| `see_canvas(sight: Sight) -> &mut Self` | How a canvas that has `sight` is seen now, and how large it is: what the client tells the plugin when the window opens, when the wheel turns or when it is moved. |
| `drag_canvas(path: impl IntoIterator<Item = Q>) -> &mut Self` | Presses the button in the first point of a canvas, goes through the others and lets it go in the last one. The points are the ones of the drawing, and a picture is taken as one of 32 by 32. |
| `click_canvas(at: impl Into<Point>) -> &mut Self` | Clicks a point of a canvas. |
| `click_figure(number: u32) -> &mut Self` | Clicks something of a canvas, by its number. |
| `drag_figure(number: u32, to: impl Into<Point>) -> &mut Self` | Drags something of a canvas to a point, by its number. |
| `right_click_canvas(at: impl Into<Point>) -> &mut Self` | Clicks a point of a canvas with the right button. |
| `hover_canvas(at: impl Into<Point>) -> &mut Self` | Puts the pointer in a point of a canvas that has `follow_pointer`. |
| `turn_wheel(at: impl Into<Point>, steps: i32) -> &mut Self` | Turns the wheel over a point of a canvas that has `follow_wheel`, up when it is more than 0. |
| `canvas() -> Vec<Figure>` | What is drawn in a canvas, from what is behind to what is in front. |
| `slot(number: u32) -> SlotLook` | What a slot shows, by its number. |
| `slide(label: &str, to: impl Into<f64>) -> &mut Self` | Moves a slider to a number. |
| `number(label: &str, to: impl Into<f64>) -> &mut Self` | Writes a number in its field, and leaves it. One without a name is called by its tip. |
| `pick(label: &str, option: &str) -> &mut Self` | Picks one of the choices of a menu, by what the user reads. |
| `paint(label: &str, color: Color) -> &mut Self` | Picks a color. |
| `tab(title: &str) -> &mut Self` | Opens a tab. |
| `shows(text: &str) -> bool` | Whether this text is written somewhere in the window. |
| `is_on(label: &str) -> bool` | Whether a switch is on. |
| `is_enabled(label: &str) -> bool` | Whether something can be used now, or is grey. |
| `value(label: &str) -> String` | What a field, a slider or a menu has now, as the user reads it. |
| `story() -> String` | Everything that is in the window, with what is in the same row together. |
