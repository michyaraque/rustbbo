use std::fmt;

use serde::{Deserialize, Serialize};

use crate::api::{Date, Furniture, Me};
use crate::color::Color;
use crate::objects::Tile;

/// One local copy of a furni. Paint it with `ghost.opacity(75)`, `ghost.outline(Color::GREEN)` or `ghost.paint(&paint)`.
/// It always lets clicks through. Removing the ghosts, leaving the room or stopping the plugin ends its lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ghost {
    /// Identifies this copy within the plugin.
    pub id: u64,
}

/// Where to show a ghost. Use a tile, `(x, y)`, `(x, y, z)` or a tile paired with an optional height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GhostPosition {
    /// The floor tile or the tile in front of the wall.
    pub tile: Tile,
    /// The absolute floor height. With `None`, the ghost rests on the stack.
    pub height: Option<f32>,
}

impl<T: Into<Tile>> From<T> for GhostPosition {
    fn from(tile: T) -> Self {
        Self { tile: tile.into(), height: None }
    }
}

impl From<(i32, i32, f32)> for GhostPosition {
    fn from((x, y, z): (i32, i32, f32)) -> Self {
        Self { tile: Tile { x, y }, height: Some(z) }
    }
}

impl<T: Into<Tile>> From<(T, Option<f32>)> for GhostPosition {
    fn from((tile, height): (T, Option<f32>)) -> Self {
        Self { tile: tile.into(), height }
    }
}

/// What tells a furni from the others of the room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FurniId {
    /// Its number.
    pub number: i32,
    /// Whether it hangs on a wall. A furni of the floor can have the same number.
    pub on_wall: bool,
}

impl From<i32> for FurniId {
    fn from(number: i32) -> Self {
        Self { number, on_wall: false }
    }
}

impl From<&Furni> for FurniId {
    fn from(furni: &Furni) -> Self {
        furni.id
    }
}

impl fmt::Display for FurniId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.number.fmt(f)
    }
}

choices! {
    /// Where something looks. `South` and `East` look to the front of the screen.
    Direction {
        /// To the right and back.
        North,
        /// To the right.
        NorthEast,
        /// To the right and front.
        East,
        /// To the front.
        SouthEast,
        /// To the left and front.
        South,
        /// To the left.
        SouthWest,
        /// To the left and back.
        West,
        /// To the back.
        NorthWest,
    }
}

starts_as!(Direction::North);

impl Direction {
    #[doc(hidden)]
    pub fn of_degrees(degrees: i32) -> Self {
        Self::ALL[(degrees.rem_euclid(360) / 45) as usize]
    }

    /// The tile beside another one in this direction.
    pub fn from(self, tile: impl Into<Tile>) -> Tile {
        let tile = tile.into();
        let (x, y) = match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        };
        Tile { x: tile.x + x, y: tile.y + y }
    }
}

/// A kind of furni of the hotel: `FurniClass::named("…")` finds it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FurniClass {
    /// Its code, which is the same in every hotel.
    pub code: String,
    /// Its name in this hotel.
    pub name: String,
    /// Whether it hangs on a wall.
    pub on_wall: bool,
    /// How many tiles it measures from left to right.
    pub width: u8,
    /// How many tiles it measures from back to front.
    pub length: u8,
    /// Whether an avatar can sit on it.
    pub can_sit: bool,
    /// Whether an avatar can lie on it.
    pub can_lie: bool,
    /// Whether an avatar can walk over it.
    pub can_walk: bool,
    /// Its own colours.
    pub colors: Vec<Color>,
}

/// How a kind of furni is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FurniShape {
    /// How much it raises what is put on it, in tiles.
    pub height: f32,
    /// Where it can look, in the order in which it turns. It is empty until the client has its pictures, which it has when there is
    /// one in the room.
    pub directions: Vec<Direction>,
}

impl FurniClass {
    /// The one with this name or this code, in capitals or not.
    pub fn named(name: impl ToString) -> Option<Self> {
        Furniture.class_named(name)
    }

    /// The ones whose name has these words, 100 at most.
    pub fn search(words: impl ToString) -> Vec<Self> {
        Furniture.search_classes(words)
    }

    /// Whether this is its name or its code, in capitals or not.
    pub fn is_called(&self, name: &str) -> bool {
        self.code.eq_ignore_ascii_case(name) || self.name.to_lowercase() == name.to_lowercase()
    }

    /// The furni of this kind that are in the room.
    pub fn in_room(&self) -> Vec<Furni> {
        Furniture.of_class(&self.code)
    }

    /// How high it is and where it can look. Nothing when it is not a kind of the hotel.
    pub fn shape(&self) -> Option<FurniShape> {
        Furniture.shape(&self.code)
    }

    /// Shows a local copy you can paint. Pass a tile or `(x, y)` for the stack height, or `(x, y, z)` for an absolute
    /// floor height. Wall furni keep their usual position. Returns `None` for invalid input or after 200 ghosts.
    pub fn show_ghost(&self, position: impl Into<GhostPosition>, direction: Direction, state: i32) -> Option<Ghost> {
        crate::api::Scenery.show_ghost(&self.code, position, direction, state)
    }
}

/// A furni of the room, as it was when you asked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Furni {
    /// What tells it from the others.
    pub id: FurniId,
    /// What it is.
    pub class: FurniClass,
    /// The name of its owner.
    pub owner: String,
    /// The number of the account of its owner.
    pub owner_id: i32,
    /// Its tile, when it is on the floor.
    pub tile: Option<Tile>,
    /// How high it is, in tiles.
    pub height: f32,
    /// Where it looks.
    pub direction: Direction,
    /// Its state: off or on, the number of a dice…
    pub state: i32,
}

/// The photo a furni of the wall shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo {
    /// The name of who took it.
    pub author: String,
    /// The number of the account of who took it.
    pub author_id: i32,
    /// When it was taken.
    pub taken: Option<Date>,
    /// What was written under it.
    pub text: String,
    /// The address of the picture: `Web.open(…)` shows it in the browser.
    pub address: Option<String>,
}

impl Furni {
    /// The photo it shows. Nothing when it is not one, or when only the hotel knows what it has.
    pub fn photo(&self) -> Option<Photo> {
        Furniture.photo(self.id)
    }

    /// Uses it, like a double click: turns on a lamp, throws a dice, opens its window…
    #[track_caller]
    pub fn use_it(&self) {
        Furniture.use_it(self.id);
    }

    /// Clicks it once.
    #[track_caller]
    pub fn click(&self) {
        Furniture.click(self.id);
    }

    /// Walks to its tile. It does nothing with a furni of the wall.
    #[track_caller]
    pub fn walk_to(&self) {
        if let Some(tile) = self.tile {
            Me.walk(tile);
        }
    }

    /// Moves it to another tile, when you have rights.
    #[track_caller]
    pub fn move_to(&self, tile: impl Into<Tile>) {
        Furniture.move_to(self.id, tile, self.direction);
    }

    /// Turns it to the next direction, when you have rights.
    #[track_caller]
    pub fn turn(&self) {
        Furniture.turn(self.id);
    }

    /// Picks it up, when it is yours or you can.
    #[track_caller]
    pub fn pick_up(&self) {
        Furniture.pick_up(self.id);
    }

    /// How it is now, when it is still in the room.
    pub fn now(&self) -> Option<Self> {
        Furniture.with_id(self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_turns_every_45_degrees_and_points_to_a_tile() {
        assert_eq!([0, 90, 315, 405, -45].map(Direction::of_degrees), {
            use Direction::*;
            [North, East, NorthWest, NorthEast, NorthWest]
        });
        assert_eq!(Direction::East.from((4, 5)), Tile { x: 5, y: 5 });
    }
}
