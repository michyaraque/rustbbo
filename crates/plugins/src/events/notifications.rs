use serde::{Deserialize, Serialize};

use crate::api::{NotificationKind, Sound};
use crate::looks::Look;

/// A notification is about to be shown in the corner.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    /// What it is about.
    pub kind: NotificationKind,
    /// What it says. You can change it.
    pub text: String,
}

choices! {
    /// Who sends an alert.
    AlertSource {
        /// The hotel, to everybody.
        Hotel,
        /// The message of the day.
        MessageOfTheDay,
    }
}

/// An alert of the hotel is about to be shown.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotelAlert {
    /// Who sends it.
    pub source: AlertSource,
    /// What it says. You can change it.
    pub text: String,
}

/// Something a moderator says to you is about to be shown.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeratorAlert {
    /// Whether it is a warning.
    pub is_warning: bool,
    /// What it says.
    pub text: String,
}

/// A sound of the client is about to play.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundPlay {
    /// Which one. Another one can take its place.
    pub sound: Sound,
}

/// A look saved in the wardrobe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLook {
    /// Its place, from 1 to 10.
    pub place: u32,
    /// The look.
    pub look: Look,
}

/// Your wardrobe, as an answer to `Looks.ask_wardrobe()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wardrobe {
    /// The looks it has.
    pub looks: Vec<SavedLook>,
}
