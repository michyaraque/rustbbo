use serde::{Deserialize, Serialize};

use crate::api::{BannedUser, RightsHolder};

/// Who has rights in your room, as you asked with `MyRoom.ask_rights()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRightsList {
    /// The number of the room.
    pub room: i32,
    /// All of them.
    pub users: Vec<RightsHolder>,
}

/// Who may not enter your room, as you asked with `MyRoom.ask_bans()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomBans {
    /// The number of the room.
    pub room: i32,
    /// All of them.
    pub users: Vec<BannedUser>,
}
