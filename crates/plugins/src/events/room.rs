use serde::{Deserialize, Serialize};

use crate::objects::Tile;
use crate::room::RoomInfo;

/// You are about to walk to a tile.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walk {
    /// The tile you will go to. You can change it.
    pub tile: Tile,
}

/// You are about to turn to look at a tile.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// The tile you will look at. You can change it.
    pub tile: Tile,
}

/// You stopped walking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrived {
    /// The tile where you are.
    pub tile: Tile,
}

/// You are about to go to a room.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnterRoom {
    /// The number of the room. You can change it.
    pub id: i32,
}

/// You are in a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomEntered {
    /// The room, with its name.
    pub room: RoomInfo,
    /// Whether you were already in it when the plugin started. When you really enter it is `false`.
    pub was_here: bool,
}

/// You are not in the room any more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLeft {
    /// The number of the room.
    pub id: i32,
}

choices! {
    /// What changes in a room.
    RoomPart {
        /// The pattern of the floor.
        Floor,
        /// The pattern of the walls.
        Walls,
        /// The landscape of the windows.
        Landscape,
        /// How thick the walls and the floor are, or whether there are walls.
        Thickness,
        /// The shape of the floor.
        Shape,
        /// A part of the floor that is hidden or shown again.
        HiddenArea,
        /// Its name, its description or its settings.
        Settings,
    }
}

/// The room is about to change. Cancel it to keep seeing it as it was.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomChange {
    /// What changes.
    pub part: RoomPart,
}
