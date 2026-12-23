use serde::{Deserialize, Serialize};

use crate::objects::{Tile, User};
use crate::room::Pose;

/// Your avatar goes to another tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// The tile you leave.
    pub from: Tile,
    /// The tile where you go.
    pub to: Tile,
    /// Whether you walk. Otherwise something carries you, such as a roller, a wired or a teleport.
    pub is_walking: bool,
}

/// Somebody of the room goes to another tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserMoved {
    /// Who.
    pub user: User,
    /// The tile they leave.
    pub from: Tile,
    /// The tile where they go.
    pub to: Tile,
    /// Whether they walk. Otherwise something carries them, such as a roller, a wired or a teleport.
    pub is_walking: bool,
}

/// Somebody of the room stopped walking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserArrived {
    /// Who.
    pub user: User,
    /// The tile where they are.
    pub tile: Tile,
}

/// Somebody of the room sat down, lay down or stood up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posed {
    /// Who.
    pub user: User,
    /// What their body does now.
    pub pose: Pose,
    /// What it did.
    pub before: Pose,
}
