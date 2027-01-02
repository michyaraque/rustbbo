//! What a plugin can ask of the client, by area.

mod ai;
mod avatar;
mod camera;
mod chat;
mod client;
mod clipboard;
mod clock;
mod collectibles;
mod console;
mod floor_editor;
mod friend_bar;
mod friends;
mod furniture;
mod groups;
mod hotel;
mod inventory;
mod keyboard;
mod looks;
mod market;
mod me;
mod mood_light;
mod my_room;
mod navigator;
mod notifications;
mod packets;
mod pets;
mod plugins;
mod pointer;
mod progress;
mod purse;
mod random;
mod room;
mod scenery;
mod shop;
mod snow_war;
mod sounds;
mod storage;
mod theme;
mod trade;
mod users;
mod web;
mod windows;
pub(crate) mod wired;

use serde::{Deserialize, Serialize};

pub use self::ai::{Ai, AiHost, AiModel, AiProgress, Talk};
pub use self::avatar::{Avatar, AvatarHost};
pub use self::camera::{Camera, CameraHost, RoomShow, Zoom};
pub use self::chat::{Chat, ChatHost, CommandInfo, PastLine};
pub use self::client::{Client, ClientHost, ClientSetting};
pub use self::clipboard::{Clipboard, ClipboardHost};
pub use self::clock::{Again, Clock, ClockHost, Date, Day, Timer, Weekday};
pub use self::collectibles::{Collectibles, CollectiblesHost};
pub use self::console::{Console, ConsoleHost};
pub use self::floor_editor::{FloorEditor, FloorEditorHost, FloorPlan};
pub use self::friend_bar::{AddedTab, BarPlan, BarTab, FriendBar, FriendBarHost, OwnTab, PlacedTab, TabPaint};
pub use self::friends::{Friend, FriendRequest, Friends, FriendsHost};
pub use self::furniture::{Furniture, FurnitureHost};
pub use self::groups::{GroupDoor, GroupEntry, GroupRole, Groups, GroupsHost};
pub use self::hotel::{Hotel, HotelHost, HotelName};
pub use self::inventory::{Inventory, InventoryHost};
pub use self::keyboard::{Keyboard, KeyboardHost};
pub use self::looks::{Looks, LooksHost};
pub use self::market::{Market, MarketHost};
pub use self::me::{Club, Expression, Me, MeHost, Myself, OwnEffect, Posture, RoomRights, Sign};
pub use self::mood_light::{Mood, MoodLight, MoodLightHost};
pub use self::my_room::{BannedUser, MyRoom, MyRoomHost, RightsHolder, RoomSettings, Trading, WhoCan};
pub use self::navigator::{Navigator, NavigatorHost};
pub use self::notifications::{NotificationKind, NotificationPicture, Notifications, NotificationsHost};
pub use self::packets::{Packets, PacketsHost};
pub use self::pets::{PetOrder, Pets, PetsHost};
pub use self::plugins::{PluginAction, PluginAnswer, PluginOffer, PluginParameter, PluginPlace, PluginSearch, Plugins, PluginsHost};
pub use self::pointer::{Pointer, PointerHost};
pub use self::progress::{Progress, ProgressHost};
pub use self::purse::{Purse, PurseHost};
pub use self::random::{Random, RandomHost};
pub use self::room::{Room, RoomHost, Vote};
pub use self::scenery::{Scenery, SceneryHost};
pub use self::shop::{Shop, ShopHost};
pub use self::snow_war::{SnowWar, SnowWarHost, SnowWarMatch, SnowWarStage};
pub use self::sounds::{Song, Sound, Sounds, SoundsHost, TraxPack, TraxState, Volume};
pub use self::storage::{Storage, StorageHost};
pub use self::theme::{Theme, ThemeHost};
pub use self::trade::{Trade, TradeHost};
pub use self::users::{BanTime, Users, UsersHost};
pub use self::web::{Body, Method, Request, Web, WebHost};
pub use self::windows::{Windows, WindowsHost};
pub use self::wired::{
    FurniValue, Holder, Wired, WiredAnswer, WiredBox, WiredChange, WiredField, WiredFieldChange, WiredFieldValue, WiredHost, WiredKind, WiredOwner,
    WiredValue, WiredVariable,
};
pub(crate) use self::{
    ai::AiCall, avatar::AvatarCall, camera::CameraCall, chat::ChatCall, client::ClientCall, clipboard::ClipboardCall, clock::ClockCall,
    collectibles::CollectiblesCall, console::ConsoleCall, floor_editor::FloorEditorCall, friend_bar::FriendBarCall, friends::FriendsCall,
    furniture::FurnitureCall, groups::GroupsCall, hotel::HotelCall, inventory::InventoryCall, keyboard::KeyboardCall, looks::LooksCall,
    market::MarketCall, me::MeCall, mood_light::MoodLightCall, my_room::MyRoomCall, navigator::NavigatorCall,
    notifications::NotificationsCall, packets::PacketsCall, pets::PetsCall, plugins::PluginsCall, pointer::PointerCall, progress::ProgressCall, purse::PurseCall,
    random::RandomCall, room::RoomCall, scenery::SceneryCall, shop::ShopCall, snow_war::SnowWarCall, sounds::SoundsCall,
    storage::StorageCall, theme::ThemeCall, trade::TradeCall, users::UsersCall, web::WebCall, windows::WindowsCall, wired::WiredCall,
};
use crate::permission::Permission;

/// A call of the table, for the documentation and the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub name: &'static str,
    pub description: &'static str,
    pub permission: Option<Permission>,
}

macro_rules! areas {
    ($($area:ident($call:ident, $host:ident)),* $(,)?) => {
        #[doc(hidden)]
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub enum Call {
            $($area($call)),*
        }

        /// A part of the client whose data a view can show.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Area {
            $($area),*
        }

        impl Area {
            pub const ALL: &'static [Self] = &[$(Self::$area),*];

            pub fn name(self) -> &'static str {
                match self { $(Self::$area => stringify!($area)),* }
            }

            pub fn entries(self) -> &'static [Entry] {
                match self { $(Self::$area => $call::ENTRIES),* }
            }
        }

        /// What the client answers with: one trait for each area.
        pub trait Host: $($host +)* {}

        impl<T: $($host +)*> Host for T {}

        impl Call {
            pub fn area(&self) -> Area {
                match self { $(Self::$area(_) => Area::$area),* }
            }

            pub fn permission(&self) -> Option<Permission> {
                match self { $(Self::$area(call) => call.permission()),* }
            }

            pub fn is_read(&self) -> bool {
                match self { $(Self::$area(call) => call.is_read()),* }
            }

            /// How a plugin writes it, such as `Me.walk((4, 7))`.
            pub fn written(&self) -> String {
                match self { $(Self::$area(call) => call.written()),* }
            }

            /// How its answer reads, such as `Some((4, 7))`.
            pub fn told(&self, reply: &[u8]) -> Option<String> {
                match self { $(Self::$area(call) => call.told(reply)),* }
            }

            #[doc(hidden)]
            pub fn replies(shapes: &mut impl crate::wire::Shapes) {
                $($call::replies(shapes);)*
            }

            pub fn answer<H: Host>(self, host: &mut H) -> Vec<u8> {
                match self { $(Self::$area(call) => call.answer(host)),* }
            }
        }
    };
}

areas! {
    Avatar(AvatarCall, AvatarHost),
    Camera(CameraCall, CameraHost),
    Chat(ChatCall, ChatHost),
    Clipboard(ClipboardCall, ClipboardHost),
    Clock(ClockCall, ClockHost),
    Collectibles(CollectiblesCall, CollectiblesHost),
    Console(ConsoleCall, ConsoleHost),
    Friends(FriendsCall, FriendsHost),
    Furniture(FurnitureCall, FurnitureHost),
    Groups(GroupsCall, GroupsHost),
    Hotel(HotelCall, HotelHost),
    Inventory(InventoryCall, InventoryHost),
    Keyboard(KeyboardCall, KeyboardHost),
    Looks(LooksCall, LooksHost),
    Market(MarketCall, MarketHost),
    Me(MeCall, MeHost),
    MoodLight(MoodLightCall, MoodLightHost),
    MyRoom(MyRoomCall, MyRoomHost),
    Navigator(NavigatorCall, NavigatorHost),
    Notifications(NotificationsCall, NotificationsHost),
    Packets(PacketsCall, PacketsHost),
    Pets(PetsCall, PetsHost),
    Pointer(PointerCall, PointerHost),
    Progress(ProgressCall, ProgressHost),
    Purse(PurseCall, PurseHost),
    Random(RandomCall, RandomHost),
    Room(RoomCall, RoomHost),
    Scenery(SceneryCall, SceneryHost),
    Shop(ShopCall, ShopHost),
    SnowWar(SnowWarCall, SnowWarHost),
    Sounds(SoundsCall, SoundsHost),
    Storage(StorageCall, StorageHost),
    Theme(ThemeCall, ThemeHost),
    Trade(TradeCall, TradeHost),
    Users(UsersCall, UsersHost),
    Web(WebCall, WebHost),
    Windows(WindowsCall, WindowsHost),
    Wired(WiredCall, WiredHost),
    Client(ClientCall, ClientHost),
    FloorEditor(FloorEditorCall, FloorEditorHost),
    FriendBar(FriendBarCall, FriendBarHost),
    Ai(AiCall, AiHost),
    Plugins(PluginsCall, PluginsHost),
}
