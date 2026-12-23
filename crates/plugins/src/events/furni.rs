use serde::{Deserialize, Serialize};

use crate::objects::Tile;
use crate::room::{Direction, Furni, FurniClass};

/// A furni was put in the room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurniAdded {
    /// The furni.
    pub furni: Furni,
}

/// A furni changed its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurniChanged {
    /// The furni, with its new state.
    pub furni: Furni,
}

/// A furni moved or turned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurniMoved {
    /// The furni, in its new place.
    pub furni: Furni,
    /// The tile where it was, when it is on the floor.
    pub from: Option<Tile>,
}

/// A furni is not in the room any more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurniRemoved {
    /// The furni, as it was.
    pub furni: Furni,
}

/// You are about to use a furni.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseFurni {
    /// The furni.
    pub furni: Furni,
}

/// You are about to put a furni of the inventory in the room.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceFurni {
    /// What it is, when the client knows it.
    pub class: Option<FurniClass>,
    /// The tile where it will be. Nothing when it goes on a wall.
    pub tile: Option<Tile>,
    /// Where it will look.
    pub direction: Direction,
}

/// You are about to move or turn a furni of the floor.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoveFurni {
    /// The furni, where it is now.
    pub furni: Furni,
    /// The tile where it will be. You can change it.
    pub tile: Tile,
    /// Where it will look. You can change it.
    pub direction: Direction,
}

/// You are about to pick a furni up.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickUpFurni {
    /// The furni.
    pub furni: Furni,
}
