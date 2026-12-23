//! The things of the client.

use std::fmt;

use serde::{Deserialize, Serialize};

pub use crate::looks::{Garment, GarmentChoice, GarmentColor, Gender, Look, LookPart};

/// A tile of the room. Where one is asked for, its two numbers do too: `Me.walk((4, 7))`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tile {
    /// It grows to the right and front of the screen.
    pub x: i32,
    /// It grows to the left and front of the screen.
    pub y: i32,
}

impl From<(i32, i32)> for Tile {
    fn from((x, y): (i32, i32)) -> Self {
        Self { x, y }
    }
}

impl From<&Self> for Tile {
    fn from(tile: &Self) -> Self {
        *tile
    }
}

/// As a plugin writes it.
impl fmt::Debug for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.x, self.y).fmt(f)
    }
}

impl fmt::Display for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, {}", self.x, self.y)
    }
}

choices! {
    /// A dance.
    Dance {
        /// Standing still.
        Stop,
        /// The usual dance.
        Normal,
        /// The Pogo Mogo, of the club.
        PogoMogo,
        /// The Duck Funk, of the club.
        DuckFunk,
        /// The Rollie, of the club.
        Rollie,
    }
}

choices! {
    /// What a friend is to you. The others see it in your profile.
    Relationship {
        /// Love: a heart.
        Heart,
        /// Friendship: a smile.
        Smile,
        /// Hate: a skull.
        Skull,
    }
}

/// What an avatar holds in the hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandItem {
    /// Its number.
    pub number: u32,
    /// Its name.
    pub name: String,
}

/// An effect of an avatar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    /// Its number.
    pub number: u32,
    /// Its name.
    pub name: String,
}

/// The group an avatar shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownGroup {
    /// The number of the group.
    pub id: i32,
    /// Its name.
    pub name: String,
}

/// A user of the room, as they were when you asked.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct User {
    /// Their place in the room, which changes every time they enter.
    pub index: i32,
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// How they look.
    pub look: Look,
    /// The group they show.
    pub group: Option<ShownGroup>,
    /// The points of their achievements.
    pub achievement_points: u32,
    /// Whether it is you.
    pub is_me: bool,
    /// Whether they are a friend of yours.
    pub is_friend: bool,
    /// What they are to you, when you have said it.
    pub relationship: Option<Relationship>,
    /// Whether you ignore them.
    pub is_ignored: bool,
    /// Whether they are of the staff of the hotel.
    pub is_staff: bool,
    /// The dance they are dancing, or `Dance::Stop`.
    pub dance: Dance,
    /// Whether they are writing.
    pub is_typing: bool,
    /// Whether they have been still for so long that they fell asleep.
    pub is_away: bool,
    /// What they hold in the hand.
    pub hand_item: Option<HandItem>,
    /// The effect they have on.
    pub effect: Option<Effect>,
}

starts_as!(Dance::Stop);
