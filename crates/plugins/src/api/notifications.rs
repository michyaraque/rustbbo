use serde::{Deserialize, Serialize};

use crate::looks::Look;
use crate::ui::Image;

choices! {
    /// What a notification is about.
    NotificationKind {
        /// Something to know.
        Info,
        /// An achievement of yours.
        Achievement,
        /// A new badge.
        BadgeReceived,
        /// Somebody gave you respect.
        Respect,
        /// The recycler has finished.
        RecyclerFinished,
        /// A pet has a new level.
        PetLevel,
        /// New messages in the forum of the room.
        RoomMessagesPosted,
        /// The song that plays.
        SoundMachine,
        /// Something of the wired.
        Wired,
        /// A new icon for the chat.
        ChatIconReceived,
        /// Something you have earned.
        Earning,
        /// A friend has come.
        FriendOnline,
        /// The treasure hunt.
        TreasureHunt,
        /// A collectible being opened.
        CollectibleOpening,
        /// A limited edition.
        Limited,
    }
}

/// The picture of a notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationPicture {
    /// A picture of the plugin: `NotificationPicture::Image(image!("bell.png"))`.
    Image(Image),
    /// The face of an avatar: `NotificationPicture::Face(user.look)`.
    Face(Look),
    /// A badge, by its code.
    Badge(String),
}

/// The notifications of the corner and the alerts.
#[plugin_macros::calls(Notifications)]
pub trait NotificationsHost {
    /// Shows a notification.
    fn show(&mut self, text: &str);

    /// Shows a notification with a picture.
    fn show_with(&mut self, text: &str, picture: NotificationPicture);

    /// Opens an alert in the middle of the screen.
    fn alert(&mut self, title: &str, text: &str);
}
