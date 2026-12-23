use serde::{Deserialize, Serialize};

use crate::api::{RoomShow, SnowWarMatch, Zoom};
use crate::objects::User;

/// The room is about to be seen closer or further.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoomChange {
    /// How close it is seen now.
    pub from: Zoom,
    /// How close it will be seen. You can change it.
    pub to: Zoom,
    /// Whether it was the wheel of the mouse, and not a button or a command.
    pub by_wheel: bool,
}

/// The room is about to be turned as in a mirror, or back.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mirror {
    /// Whether it will be seen as in a mirror.
    pub mirrored: bool,
}

/// The whole room is about to turn, shake or light up.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomShowStart {
    /// What it will do.
    pub show: RoomShow,
}

/// A wired of the room is about to know that you clicked a user.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredClick {
    /// The user you clicked. Nothing when it is a bot or a pet.
    pub user: Option<User>,
}

/// A photo has been taken with the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhotoTaken {
    /// How many photos the camera has now, with this one.
    pub photos: u32,
    /// Whether no more fit: the next one takes the place of another.
    pub is_full: bool,
}

/// A SnowWar match goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnowWarChange {
    /// How the match goes now. Nothing when it is over and you left.
    pub now: Option<SnowWarMatch>,
}
