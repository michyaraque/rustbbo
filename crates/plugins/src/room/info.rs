use serde::{Deserialize, Serialize};

use crate::api::RoomRights;
use crate::objects::Tile;

/// The room where you are, as it was when you asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInfo {
    /// The number of the room: `Room.go(id)` takes you to it.
    pub id: i32,
    /// Its name. Empty while the hotel has not told it yet.
    pub name: String,
    /// The name of its owner.
    pub owner: String,
    /// What its owner wrote about it.
    pub description: String,
    /// How many people fit in it.
    pub most_users: i32,
    /// The likes it has.
    pub score: i32,
    /// Its tags.
    pub tags: Vec<String>,
    /// What you can do in it.
    pub rights: RoomRights,
    /// How many tiles it measures from left to right.
    pub width: i32,
    /// How many tiles it measures from back to front.
    pub length: i32,
    /// The tile of the door, when it has one.
    pub door: Option<Tile>,
}

impl RoomInfo {
    /// Whether you can move the furni of others.
    pub fn can_build(&self) -> bool {
        self.rights != RoomRights::Visitor
    }

    /// Whether the room is yours.
    pub fn is_mine(&self) -> bool {
        self.rights == RoomRights::Owner
    }
}
