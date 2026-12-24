//! The windows of the client and those of the plugin.

#[cfg(not(target_family = "wasm"))]
use crate::actions::Action;
use crate::api::Windows;

choices! {
    /// A window of the client.
    Page {
        /// The settings.
        Settings,
        /// The inventory.
        Inventory,
        /// The shop.
        Catalog,
        /// The navigator, to look for rooms.
        Navigator,
        /// The list of friends.
        Friends,
        /// The conversations with your friends.
        Messages,
        /// The editor of your look, with your effects.
        LookEditor,
        /// The achievements.
        Achievements,
        /// The quests.
        Quests,
        /// The tasks of the day.
        DailyTasks,
        /// The first of your reward tracks.
        RewardTrack,
        /// The rankings of badges.
        Leaderboards,
        /// The calendar of the campaign, when there is one.
        Calendar,
        /// The safe with what you have earned.
        Earnings,
        /// The club: its days and its gifts.
        Club,
        /// Your collectibles.
        Collectibles,
        /// The groups of the hotel and your invitations.
        Groups,
        /// The forums of your groups.
        Forums,
        /// The menu of the wired of the room.
        WiredMenu,
        /// The book about safety.
        SafetyBook,
        /// The book with the rules of the hotel.
        RuleBook,
        /// The help.
        Help,
        /// The camera.
        Camera,
        /// What was said in the room.
        ChatHistory,
        /// The information of the room.
        RoomInfo,
        /// The editor of the floor of the room.
        FloorEditor,
        /// The list of the furni of the room.
        FurniList,
        /// The list of the users of the room.
        UserList,
    }
}

choices! {
    /// A part of the screen that can be hidden.
    ScreenPart {
        /// The information of the user or the furni that is selected.
        Information,
        /// The tools of the room, on the left.
        RoomTools,
        /// The column on the right: your money, the group of the room, the events and the offers.
        Side,
        /// Your friends, in the bottom bar.
        Friends,
        /// The bottom bar with its icons.
        Bar,
        /// The mark over the head of those you ignore.
        IgnoredMark,
    }
}

impl ScreenPart {
    /// Hides it until it is shown again or the plugin stops.
    pub fn hide(self) {
        crate::api::Theme.hide(self);
    }

    /// Shows it again.
    pub fn show(self) {
        crate::api::Theme.show(self);
    }
}

impl Page {
    /// Opens it, or brings it to the front.
    #[track_caller]
    pub fn open(self) {
        Windows.open_page(self);
    }

    /// Closes it.
    #[track_caller]
    pub fn close(self) {
        Windows.close_page(self);
    }

    /// Lets it open always, also with the commands and the buttons of the client, until it is locked again or the plugin stops. These
    /// have conditions: `UserList`, `FurniList`, `FloorEditor`, `Camera` and `WiredMenu`. What is done in it is still for the hotel
    /// to accept.
    #[track_caller]
    pub fn unlock(self) {
        Windows.unlock_page(self);
    }

    /// Gives it its conditions back.
    #[track_caller]
    pub fn lock(self) {
        Windows.lock_page(self);
    }

    /// Whether it is open now.
    pub fn is_open(self) -> bool {
        Windows.is_page_open(self)
    }
}

/// A window of the plugin: the constant with the name of its method, in capitals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opener(&'static str);

impl Opener {
    #[doc(hidden)]
    pub const fn new(path: &'static str) -> Self {
        Self(path)
    }

    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn among(self, actions: &[Action]) -> usize {
        actions.iter().position(|action| action.is_called(self.0)).expect("the constant is of a window of the plugin")
    }

    /// Opens it, or brings it to the front.
    #[track_caller]
    pub fn open(self) {
        Windows.show(self.0, true);
    }

    /// Closes it.
    #[track_caller]
    pub fn close(self) {
        Windows.show(self.0, false);
    }
}
