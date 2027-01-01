//! What happens in the client. The table of `Events` is the list.

mod ai;
mod belongings;
mod camera;
mod chat;
mod collectibles;
mod friends;
mod furni;
mod groups;
mod market;
mod mood_light;
mod movement;
mod my_room;
mod navigator;
mod notifications;
mod packed;
mod packets;
mod pets;
mod pointer;
mod progress;
mod quiz;
mod room;
mod started;
mod steps;
mod texts;
mod users;
mod web;
mod windows;
mod wired;

pub use self::ai::{AiReply, AiTool};
pub use self::belongings::{
    BadgeArrived, BotArrived, FurniArrived, FurniGone, InventoryLoaded, Payment, PetArrived, TradeAsked, TradeChanged, TradeClosed,
    TradeCompleted, TradeOpened,
};
pub use self::camera::{Mirror, PhotoTaken, RoomShowStart, SnowWarChange, WiredClick, ZoomChange};
#[doc(hidden)]
pub use self::chat::INKS;
pub use self::chat::{Blocked, Completion, Line, Speech, Typing, Written};
pub use self::collectibles::Collections;
pub use self::friends::{FriendBarClick, Invitation, PrivateMessage};
pub use self::furni::{FurniAdded, FurniChanged, FurniMoved, FurniRemoved, MoveFurni, PickUpFurni, PlaceFurni, UseFurni};
pub use self::groups::{ForumOpened, Group, GroupMember, GroupMembers, MyGroups};
pub use self::market::{MarketFound, MarketPrices, MarketSales, ShopOffers, ShopPages};
pub use self::mood_light::Moods;
pub use self::movement::{Moved, Posed, UserArrived, UserMoved};
pub use self::my_room::{RoomBans, RoomRightsList};
pub use self::navigator::{FoundRooms, NavigatorResults, RoomSearch};
pub use self::notifications::{
    AlertSource, CollectibleLook, CollectibleLooks, FeaturedLooks, HotelAlert, ModeratorAlert, Notification, SavedLook, SoundPlay, Wardrobe,
};
pub use self::packets::{PacketIn, PacketOut};
pub use self::pets::{PetCare, PetOrders};
pub use self::pointer::{Click, DoubleClick, Hover, KeyPress, KeyRelease, RightClick};
pub use self::progress::{
    AchievementUnlocked, Achievements, DailyTasks, PrizeWon, QuestAdvanced, QuestCompleted, Quests, TaskAdvanced, TrackAdvanced,
};
pub use self::quiz::{PollOffer, QuizAsked, QuizFinished, QuizVoted};
pub use self::room::{Arrived, EnterRoom, RoomChange, RoomEntered, RoomLeft, RoomPart, Turn, Walk};
pub use self::started::{SettingsChanged, Started};
#[doc(hidden)]
pub use self::steps::{Step, Steps};
pub use self::texts::{ClickableWords, ShownText, TextPlace, WordLook, WordsClicked};
pub use self::users::{
    Badges, Danced, Doorbell, EffectChange, Expressed, HandItemChange, Profile, Renamed, Respected, Signed, UserAway, UserChange,
    UserTyping, Wear,
};
pub use self::web::{Answer, WebPage, WebReply};
pub use self::windows::{Answered, Closed, FloorChange, FloorPlanChange, Opened, Opening};
pub use crate::api::WiredAnswer;
pub use self::wired::{WiredError, WiredErrors, WiredLoad, WiredValueChange, WiredValues, WiredVariables};
use crate::api::{Friend, FriendRequest, RoomSettings, Song};
use crate::objects::User;
use crate::packets::PacketName;
use crate::program::Part;

#[doc(hidden)]
pub trait Cancel {
    fn is_cancelled(&self) -> bool;
}

#[doc(hidden)]
pub use self::packed::{Happening, Message, Packed};

/// Written by `#[events]`. Its name is what Rust says when a struct has two.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "the events of `{Self}` never run: `#[events]` is missing over this `impl`",
    label = "write `#[events]` over this `impl`"
)]
pub trait OnlyOneEventsForEachStruct: Part {
    const HEARD: &'static [EventKind];
    const PACKETS: &'static [PacketName];

    #[doc(hidden)]
    fn hear(&mut self, event: &mut Packed);
}

/// Everything a plugin can listen to. Write only the ones you need, under `#[events]`.
///
/// What is received as `&mut` has not happened yet: it can be changed or cancelled.
#[allow(unused_variables)]
#[plugin_macros::event_table]
pub trait Events: OnlyOneEventsForEachStruct {
    /// The plugin has just started and has its settings.
    fn started(&mut self, started: &Started) {}

    /// Your settings are ready, or one of them has just changed: the place to make the client do what they say.
    ///
    /// It runs once when the plugin starts, and again after a window, a command, a key or an event changes a field that is saved.
    fn settings_changed(&mut self, changed: &SettingsChanged) {}
    /// You are about to walk to a tile.
    fn walk(&mut self, step: &mut Walk) {}

    /// You are about to turn to look at somebody, or because you dragged your avatar.
    fn turn(&mut self, turn: &mut Turn) {}

    /// You stopped walking.
    fn arrived(&mut self, arrived: &Arrived) {}

    /// You go to another tile: a step of yours, or something carries you.
    fn moved(&mut self, moved: &Moved) {}

    /// You are about to go to a room.
    #[needs(Travel)]
    fn enter_room(&mut self, enter: &mut EnterRoom) {}

    /// You entered a room and its name is known. A plugin that starts while you are in one is told of it too, with
    /// `entered.was_here`.
    fn room_entered(&mut self, entered: &RoomEntered) {}

    /// You left the room.
    fn room_left(&mut self, left: &RoomLeft) {}

    /// The room is about to change its floor, its walls, its shape or its settings.
    fn room_change(&mut self, change: &mut RoomChange) {}

    /// You clicked something, and nothing happened yet.
    #[needs(Users)]
    fn click(&mut self, click: &mut Click) {}

    /// You clicked something twice, and nothing happened yet for the second time.
    #[needs(Users)]
    fn double_click(&mut self, click: &mut DoubleClick) {}

    /// You clicked something with the right button, and nothing happened yet.
    #[needs(Users)]
    fn right_click(&mut self, click: &mut RightClick) {}

    /// The pointer is over something else.
    #[needs(Users)]
    fn hover(&mut self, hover: &Hover) {}

    /// A key goes down. While you write, only the ones that write nothing, such as F6 or Ctrl and a letter.
    fn key_pressed(&mut self, press: &mut KeyPress) {}

    /// A key goes up. Only for the keys that `key_pressed` tells.
    fn key_released(&mut self, release: &KeyRelease) {}

    /// Somebody put a furni in the room.
    fn furni_added(&mut self, added: &FurniAdded) {}

    /// A furni changed its state.
    fn furni_changed(&mut self, changed: &FurniChanged) {}

    /// A furni moved or turned.
    fn furni_moved(&mut self, moved: &FurniMoved) {}

    /// Somebody picked a furni up.
    fn furni_removed(&mut self, removed: &FurniRemoved) {}

    /// You are about to use a furni.
    fn use_furni(&mut self, used: &mut UseFurni) {}

    /// You are about to put a furni in the room.
    fn place_furni(&mut self, place: &mut PlaceFurni) {}

    /// You are about to move or turn a furni.
    #[needs(Furni)]
    fn move_furni(&mut self, moved: &mut MoveFurni) {}

    /// You are about to pick a furni up.
    fn pick_up_furni(&mut self, picked: &mut PickUpFurni) {}

    /// The room is about to be seen closer or further.
    fn zoom(&mut self, zoom: &mut ZoomChange) {}

    /// The room is about to be turned as in a mirror.
    fn mirror(&mut self, mirror: &mut Mirror) {}

    /// The whole room is about to turn, shake or light up.
    fn room_show(&mut self, start: &mut RoomShowStart) {}

    /// A wired is about to know that you clicked a user. Cancel it to open their menu instead.
    #[needs(Users)]
    fn wired_click(&mut self, click: &mut WiredClick) {}

    /// A value of the wired of a user, a furni or the room changed, among those the client is told of.
    fn wired_value(&mut self, change: &WiredValueChange) {}

    /// The values you asked for with `ask_wired_values()` or `Wired.ask_values(…)` arrived.
    fn wired_values(&mut self, values: &WiredValues) {}

    /// The variables you asked for with `Wired.ask_variables()` arrived.
    fn wired_variables(&mut self, variables: &WiredVariables) {}

    /// A SnowWar match started, went on or finished.
    fn snow_war(&mut self, change: &SnowWarChange) {}

    /// Somebody said something in the room, before it is shown.
    #[needs(Chat)]
    fn chat(&mut self, line: &mut Line) {}

    /// You are about to say something in the room.
    #[needs(Speak)]
    fn speak(&mut self, speech: &mut Speech) {}

    /// The others are about to see that you are writing, or that you stopped.
    fn typing(&mut self, typing: &mut Typing) {}

    /// The text of the chat box changed.
    #[needs(Speak)]
    fn chat_written(&mut self, written: &Written) {}

    /// Tab was pressed in the chat box: add what it can be completed with.
    #[needs(Speak)]
    fn complete(&mut self, completion: &mut Completion) {}

    /// You wrote too fast and cannot speak for a while.
    fn chat_blocked(&mut self, blocked: &Blocked) {}

    /// Somebody entered the room. Those who were there before you do not enter: `Users.all()` has them.
    #[needs(Users)]
    fn user_entered(&mut self, user: &User) {}

    /// A window of the client is about to open. The settings always open.
    fn page_opening(&mut self, window: &mut Opening) {}

    /// A window of the client has opened.
    fn page_opened(&mut self, window: &Opened) {}

    /// A window of the client has closed.
    fn page_closed(&mut self, window: &Closed) {}

    /// The user answered what you asked with `Windows.confirm` or `Windows.ask`.
    fn answered(&mut self, answer: &Answered) {}

    /// A part of the inventory you asked for has arrived.
    #[needs(Inventory)]
    fn inventory_loaded(&mut self, loaded: &InventoryLoaded) {}

    /// You have a furni more in the inventory.
    #[needs(Inventory)]
    fn furni_arrived(&mut self, arrived: &FurniArrived) {}

    /// You have a furni less in the inventory.
    #[needs(Inventory)]
    fn furni_gone(&mut self, gone: &FurniGone) {}

    /// You have a new badge.
    #[needs(Inventory)]
    fn badge_arrived(&mut self, arrived: &BadgeArrived) {}

    /// You have a pet more in the inventory.
    #[needs(Inventory)]
    fn pet_arrived(&mut self, arrived: &PetArrived) {}

    /// You have a bot more in the inventory.
    #[needs(Inventory)]
    fn bot_arrived(&mut self, arrived: &BotArrived) {}

    /// Your collections arrived, after `Collectibles.ask()`.
    #[needs(Inventory)]
    fn collections(&mut self, collections: &Collections) {}

    /// You have gained or spent some money.
    #[needs(Purse)]
    fn payment(&mut self, payment: &Payment) {}

    /// You are about to ask somebody for a trade.
    #[needs(SeeTrade)]
    fn trade_asked(&mut self, asked: &mut TradeAsked) {}

    /// A trade is about to open, asked by you or by the other one.
    #[needs(SeeTrade)]
    fn trade_opened(&mut self, opened: &mut TradeOpened) {}

    /// Something of the open trade has changed.
    #[needs(SeeTrade)]
    fn trade_changed(&mut self, changed: &TradeChanged) {}

    /// A trade has ended well.
    #[needs(SeeTrade)]
    fn trade_completed(&mut self, completed: &TradeCompleted) {}

    /// A trade has been closed without exchanging anything.
    #[needs(SeeTrade)]
    fn trade_closed(&mut self, closed: &TradeClosed) {}

    /// The pages of the shop arrived, after `Shop.ask_pages()`.
    #[needs(Shop)]
    fn shop_pages(&mut self, found: &ShopPages) {}

    /// What a page of the shop sells arrived, after `page.ask_offers()`.
    #[needs(Shop)]
    fn shop_offers(&mut self, found: &ShopOffers) {}

    /// The offers of the marketplace arrived, after `Market.ask(…)`.
    #[needs(Shop)]
    fn market_found(&mut self, found: &MarketFound) {}

    /// The prices of a furni arrived, after `Market.ask_prices(…)`.
    #[needs(Shop)]
    fn market_prices(&mut self, prices: &MarketPrices) {}

    /// What you sell arrived, after `Market.ask_sales(…)`.
    #[needs(Shop)]
    fn market_sales(&mut self, sales: &MarketSales) {}

    /// The rooms you asked for with `Navigator.ask(…)` arrived.
    #[needs(Navigator)]
    fn found_rooms(&mut self, found: &FoundRooms) {}

    /// The navigator is about to look for rooms.
    #[needs(Navigator)]
    fn room_search(&mut self, search: &mut RoomSearch) {}

    /// The navigator has found the rooms the player looks for, and is about to show them.
    #[needs(Navigator)]
    fn navigator_results(&mut self, results: &mut NavigatorResults) {}

    /// Your achievements arrived, after `Progress.ask_achievements()`.
    #[needs(Progress)]
    fn achievements(&mut self, achievements: &Achievements) {}

    /// The quests arrived, after `Progress.ask_quests()`.
    #[needs(Progress)]
    fn quests(&mut self, quests: &Quests) {}

    /// The daily tasks arrived, after `Progress.ask_daily_tasks()`.
    #[needs(Progress)]
    fn daily_tasks(&mut self, tasks: &DailyTasks) {}

    /// You have reached a level of an achievement.
    #[needs(Progress)]
    fn achievement_unlocked(&mut self, unlocked: &AchievementUnlocked) {}

    /// You have done something of a quest.
    #[needs(Progress)]
    fn quest_advanced(&mut self, advanced: &QuestAdvanced) {}

    /// You have finished a quest.
    #[needs(Progress)]
    fn quest_completed(&mut self, completed: &QuestCompleted) {}

    /// You have done something of a daily task.
    #[needs(Progress)]
    fn task_advanced(&mut self, advanced: &TaskAdvanced) {}

    /// You have more points in a track of prizes.
    #[needs(Progress)]
    fn track_advanced(&mut self, advanced: &TrackAdvanced) {}

    /// You have won something in the calendar, the recycler or making things.
    #[needs(Progress)]
    fn prize_won(&mut self, won: &PrizeWon) {}

    /// A page you asked for with `Web.ask(…)` or `Web.send(…)` has answered.
    #[needs(Web)]
    fn web_page(&mut self, page: &WebPage) {}

    /// One of the messages you name over it arrives: `#[packets(Incoming::Chat)]`.
    #[needs(Packets)]
    fn packet_in(&mut self, packet: &mut PacketIn) {}

    /// The client is about to send one of the messages you name over it: `#[packets(Outgoing::Dance)]`.
    #[needs(Packets)]
    fn packet_out(&mut self, packet: &mut PacketOut) {}
    /// Somebody left the room.
    #[needs(Users)]
    fn user_left(&mut self, user: &User) {}

    /// Somebody of the room, you included, changed their look, their motto or their points.
    #[needs(Users)]
    fn user_changed(&mut self, change: &UserChange) {}

    /// Somebody of the room has another name.
    #[needs(Users)]
    fn user_renamed(&mut self, renamed: &Renamed) {}

    /// Somebody of the room, you included, goes to another tile: a step of theirs, or something carries them.
    #[needs(Users)]
    #[joined]
    fn user_moved(&mut self, moved: &UserMoved) {}

    /// Somebody of the room, you included, stopped walking.
    #[needs(Users)]
    fn user_arrived(&mut self, arrived: &UserArrived) {}

    /// Somebody of the room, you included, sat down, lay down or stood up.
    #[needs(Users)]
    fn user_posed(&mut self, posed: &Posed) {}

    /// Somebody of the room started to dance, or stopped.
    #[needs(Users)]
    fn user_danced(&mut self, danced: &Danced) {}

    /// Somebody of the room, you included, waves, laughs or makes another gesture.
    #[needs(Users)]
    fn user_expressed(&mut self, expressed: &Expressed) {}

    /// Somebody of the room, you included, holds a sign up.
    #[needs(Users)]
    fn user_signed(&mut self, signed: &Signed) {}

    /// Somebody of the room, you included, has another effect on.
    #[needs(Users)]
    fn user_effect(&mut self, change: &EffectChange) {}

    /// Somebody rings at the door of a room where you can let them in, before the client shows it.
    #[needs(Users)]
    fn doorbell(&mut self, bell: &mut Doorbell) {}

    /// Somebody of the room started to write, or stopped.
    #[needs(Users)]
    fn user_typing(&mut self, typing: &UserTyping) {}

    /// Somebody of the room fell asleep, or came back.
    #[needs(Users)]
    fn user_away(&mut self, away: &UserAway) {}

    /// Somebody of the room has something else in the hand.
    #[needs(Users)]
    fn user_hand_item(&mut self, change: &HandItemChange) {}

    /// Somebody of the room received respect.
    #[needs(Users)]
    fn user_respected(&mut self, respected: &Respected) {}

    /// The badges somebody wears arrived: you asked for them, or they have just changed them.
    #[needs(Users)]
    fn badges(&mut self, badges: &Badges) {}

    /// A profile you asked for with `ask_profile` arrived.
    #[needs(Users)]
    fn profile(&mut self, profile: &Profile) {}

    /// You are about to change your look.
    #[needs(Look)]
    fn wear(&mut self, wear: &mut Wear) {}

    /// The wardrobe you asked for with `Looks.ask_wardrobe()` arrived.
    #[needs(Look)]
    fn wardrobe(&mut self, wardrobe: &Wardrobe) {}

    /// The settings of your room arrived, after `MyRoom.ask_settings()`.
    #[needs(RoomSettings)]
    fn room_settings(&mut self, settings: &RoomSettings) {}

    /// Those with rights in your room arrived, after `MyRoom.ask_rights()`.
    #[needs(Moderate)]
    fn room_rights(&mut self, rights: &RoomRightsList) {}

    /// Those who are banned from your room arrived, after `MyRoom.ask_bans()`.
    #[needs(Moderate)]
    fn room_bans(&mut self, bans: &RoomBans) {}

    /// The lights of the dimmer of the room arrived, after `MoodLight.ask()`.
    #[needs(Furni)]
    fn moods(&mut self, moods: &Moods) {}

    /// How a pet is arrived, after `pet.ask_care()`.
    fn pet_care(&mut self, care: &PetCare) {}

    /// The orders of a pet arrived, after `pet.ask_orders()`.
    fn pet_orders(&mut self, orders: &PetOrders) {}

    /// Somebody asks the whole room a question.
    fn quiz_asked(&mut self, question: &QuizAsked) {}

    /// Somebody of the room answered the question.
    #[needs(Users)]
    fn quiz_voted(&mut self, vote: &QuizVoted) {}

    /// The question of the room is over.
    fn quiz_finished(&mut self, result: &QuizFinished) {}

    /// The hotel is about to ask whether you want to answer a poll.
    fn poll_offered(&mut self, poll: &mut PollOffer) {}

    /// You have taken a photo with the camera.
    fn photo_taken(&mut self, photo: &PhotoTaken) {}

    /// A friend has come to the hotel.
    #[needs(Friends)]
    fn friend_online(&mut self, friend: &Friend) {}

    /// A friend has left the hotel.
    #[needs(Friends)]
    fn friend_offline(&mut self, friend: &Friend) {}

    /// Somebody asks to be your friend.
    #[needs(Friends)]
    fn friend_request(&mut self, request: &FriendRequest) {}

    /// A private message has arrived and is about to be shown.
    #[needs(Messages)]
    fn private_message(&mut self, message: &mut PrivateMessage) {}

    /// You are about to send a private message.
    #[needs(Messages)]
    fn send_private_message(&mut self, message: &mut PrivateMessage) {}

    /// A friend invites you to a room.
    #[needs(Messages)]
    fn invitation(&mut self, invitation: &mut Invitation) {}

    /// Your groups arrived, after `Groups.ask_mine()`.
    #[needs(Groups)]
    fn my_groups(&mut self, groups: &MyGroups) {}

    /// The group you asked for with `Groups.ask(id)` arrived.
    fn group(&mut self, group: &Group) {}

    /// The members you asked for with `Groups.ask_members(id, page)` arrived.
    fn group_members(&mut self, members: &GroupMembers) {}

    /// The forum of a group has been opened.
    fn forum_opened(&mut self, forum: &ForumOpened) {}

    /// A notification is about to be shown in the corner.
    fn notification(&mut self, notification: &mut Notification) {}

    /// An alert of the hotel is about to be shown.
    fn hotel_alert(&mut self, alert: &mut HotelAlert) {}

    /// Something a moderator says to you is about to be shown. It can be stopped, and not changed.
    #[needs(ModeratorAlerts)]
    fn moderator_alert(&mut self, alert: &mut ModeratorAlert) {}

    /// A sound of the client is about to play.
    fn sound(&mut self, play: &mut SoundPlay) {}

    /// A song starts in the room.
    fn song_started(&mut self, song: &Song) {}

    /// A text that somebody wrote is about to be read: a bubble, a note, a motto, a forum… Choose which words of it can be clicked.
    ///
    /// It comes once for each text, and again after you change something in a window of the plugin.
    #[needs(Chat)]
    fn text_shown(&mut self, text: &mut ShownText) {}

    /// A private message is about to be read. It is as `text_shown`, with another permission.
    #[needs(Messages)]
    fn message_shown(&mut self, message: &mut ShownText) {}

    /// You clicked words that this plugin made clickable in `text_shown` or in `message_shown`.
    fn words_clicked(&mut self, click: &WordsClicked) {}

    /// What is drawn in the editor of the floor changed: once when it opens, and once for each stroke of the player.
    fn floor_plan(&mut self, change: &FloorPlanChange) {}

    /// A request you sent with `Web.request(…)` has answered, also when its page said no.
    #[needs(Web)]
    fn web_reply(&mut self, reply: &WebReply) {}

    /// You clicked a tab that the plugin added with `FriendBar.arrange(…)`. Nothing changes by itself: arrange the bar again, open a
    /// window or do what the tab is for.
    fn friend_bar_clicked(&mut self, click: &FriendBarClick) {}

    /// Your collectible looks arrived, after `Looks.ask_collectibles()`.
    #[needs(Look)]
    fn collectible_looks(&mut self, collectibles: &CollectibleLooks) {}

    /// The looks that are worn the most arrived, after `Looks.ask_featured()`.
    fn featured_looks(&mut self, featured: &FeaturedLooks) {}

    /// The AI has answered what you said with `Ai.ask(…)`, or could not.
    #[needs(Ai)]
    fn ai_reply(&mut self, reply: &AiReply) {}

    /// The AI has used one of the tools of a talk, and goes on.
    #[needs(Ai)]
    fn ai_tool(&mut self, tool: &AiTool) {}

    /// A box of the wired that you asked for with `Wired.ask_box(…)`, or that you set up with `Wired.set_up(…)`.
    fn wired_box(&mut self, answer: &WiredAnswer) {}

    /// The work of the wired of the room that you asked for with `Wired.ask_load()` arrived.
    fn wired_load(&mut self, load: &WiredLoad) {}

    /// What has failed in the wired, that you asked for with `Wired.ask_errors()`, arrived.
    fn wired_errors(&mut self, errors: &WiredErrors) {}
}
