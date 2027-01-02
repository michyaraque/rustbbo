//! What a plugin can do with the client. What it uses is the truth, and its `Cargo.toml` has to declare the same.

macro_rules! permissions {
    ($($(#[doc = $help:literal])+ $name:ident = $import:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[non_exhaustive]
        pub enum Permission {
            $($(#[doc = $help])+ $name),*
        }

        impl Permission {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            /// How it is written everywhere: in `Cargo.toml`, in the messages, in the reference and as the function a program imports.
            pub fn name(self) -> &'static str {
                match self { $(Self::$name => $import),* }
            }

            pub fn of(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|permission| permission.name() == name)
            }

            pub fn description(self) -> &'static str {
                match self { $(Self::$name => concat!($($help),+).trim_ascii_start()),* }
            }
        }

        #[doc(hidden)]
        pub mod gates {
            gate!(Free = "free");
            $(gate!($name = $import);)*
        }
    };
}

macro_rules! gate {
    ($name:ident = $import:literal) => {
        pub struct $name;

        impl crate::guest::Gate for $name {
            #[cfg(all(target_family = "wasm", not(feature = "host")))]
            #[allow(unsafe_code)]
            fn cross(call: &[u8]) -> usize {
                #[link(wasm_import_module = "client")]
                unsafe extern "C" {
                    #[link_name = $import]
                    fn cross(call: *const u8, length: usize) -> usize;
                }
                // SAFETY: the client only reads `length` bytes from `call`, which are the ones of the slice.
                unsafe { cross(call.as_ptr(), call.len()) }
            }
        }
    };
}

pub const FREE: &str = "free";
pub const REPLY: &str = "reply";

permissions! {
    /// Move your avatar.
    Walk = "walk",
    /// Click in the room for you.
    Click = "click",
    /// Use, move and pick up the furni of the room in your name.
    Furni = "furni",
    /// Take you to other rooms.
    Travel = "travel",
    /// Change your look, motto, dance, gestures and home room.
    Look = "look",
    /// Write in the chat in your name.
    Speak = "speak",
    /// Read what is said in the room and what others write in notes, mottos, descriptions and forums, and who does.
    Chat = "chat",
    /// See who is in the room: their names, looks and profiles, and what they do in it.
    Users = "users",
    /// Give respect, ask to trade or to be friends, and ignore users in your name.
    Interact = "interact",
    /// Kick, mute and ban users in the rooms where you may, give or take rights, and answer who rings at the door.
    Moderate = "moderate",
    /// See and change the settings of your rooms: their name, who may enter and what may be done there.
    RoomSettings = "room_settings",
    /// See what moderators say to you, and hide it.
    ModeratorAlerts = "moderator_alerts",
    /// See your friends, follow them, accept them and remove them.
    Friends = "friends",
    /// Read and write your private messages.
    Messages = "messages",
    /// Join and leave groups, and choose the one you show.
    Groups = "groups",
    /// See the furni, badges, bots and pets you have.
    Inventory = "inventory",
    /// Place things of your inventory in the room and choose the badges you wear.
    UseInventory = "use_inventory",
    /// See what is offered in your trades, and stop them from opening.
    SeeTrade = "see_trade",
    /// Trade in your name: ask for a trade, add your furni, accept and confirm. What is traded does not come back.
    Trade = "trade",
    /// See your credits and your other currencies. It cannot spend them.
    Purse = "purse",
    /// Look at the shop and the marketplace, and open the window that asks whether to buy. Only you can accept it.
    Shop = "shop",
    /// Look for rooms, change what the navigator shows and your favourite rooms.
    Navigator = "navigator",
    /// See your achievements, quests, daily tasks and prizes.
    Progress = "progress",
    /// Begin and leave quests in your name.
    Quests = "quests",
    /// Write in the clipboard.
    Clipboard = "clipboard",
    /// Read what you have copied, only when you click something in its window.
    ReadClipboard = "read_clipboard",
    /// Ask for and send things to the pages it names, which know nothing about you unless it tells them.
    Web = "web",
    /// Read and change everything the client and the hotel say to each other, private messages too, and act in your name.
    /// It cannot sign in for you, see your account or spend your money.
    Packets = "packets",
    /// Change the values of the wired of the rooms where you may. That can also move and turn their furni and users.
    Wired = "wired",
    /// Change how the hotel sets up the client, such as the pictures of the hotel view.
    ExternalVariables = "external_variables",
    /// Repeat what its other permissions allow, such as speaking or using furni, without you doing anything and also while you
    /// are away.
    Automation = "automation",
    /// Change the floor of the rooms where you may, for everybody, only when you click something in its window.
    Floor = "floor",
    /// Use the AI you have chosen, which can cost you money, and tell it what the plugin can see.
    Ai = "ai",
    /// Use your other plugins: their commands, menus, windows and panels, and what they show.
    Plugins = "plugins",
}
