use serde::{Deserialize, Serialize};

use crate::objects::{Tile, User};
use crate::room::{Bot, Furni, Pet};

/// What is under the pointer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// Nothing: the background.
    Nothing,
    /// A tile of the floor.
    Tile(Tile),
    /// A wall of the room.
    Wall,
    /// A user.
    User(User),
    /// A bot.
    Bot(Bot),
    /// A pet.
    Pet(Pet),
    /// A furni, on the floor or on a wall.
    Furni(Furni),
    /// A window, a menu or a bar.
    Window,
}

impl Target {
    /// The user, when it is one.
    pub fn user(&self) -> Option<&User> {
        if let Self::User(user) = self { Some(user) } else { None }
    }

    /// The furni, when it is one.
    pub fn furni(&self) -> Option<&Furni> {
        if let Self::Furni(furni) = self { Some(furni) } else { None }
    }
}

/// The keys that are held while something happens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The Ctrl key, Cmd on a Mac.
    pub ctrl: bool,
    /// The Alt key, Option on a Mac.
    pub alt: bool,
    /// The Shift key.
    pub shift: bool,
}

impl Held {
    /// Whether none of them is held.
    pub fn is_none(self) -> bool {
        self == Self::default()
    }
}
