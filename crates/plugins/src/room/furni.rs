use std::fmt;

use serde::{Deserialize, Serialize};

use crate::api::{Date, Furniture, Me};
use crate::color::Color;
use crate::objects::Tile;
use crate::room::FurniSpot;

/// The hotel numbers the furni of the Builders Club from here.
const FIRST_LENT: i32 = i32::MAX - 0xFFFF;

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
    /// What makes a furni be like another, to paint them together.
    Alike {
        /// They are painted with the same colour, whatever they are.
        Color,
        /// They are of the same kind, with any colour.
        Kind,
        /// They are of the same kind and painted with the same colour.
        KindAndColor,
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

/// How one of a kind of furni looks. What is `None` stays as it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FurniLook {
    /// Where it looks, when it is one of the directions it has.
    pub direction: Option<Direction>,
    /// Its state.
    pub state: Option<i32>,
    /// Its colour, when it is a block of the Builders Club and this is one of its palette.
    pub color: Option<Color>,
}

/// Where a furni that goes with the pointer would be left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CarriedSpot {
    /// What it is.
    pub class: FurniClass,
    /// The tile under the pointer.
    pub tile: Tile,
    /// Where it looks.
    pub direction: Direction,
    /// How high it is shown, in tiles.
    pub height: f32,
    /// Whether the hotel lets it be there.
    pub fits: bool,
}

impl FurniClass {
    /// The one with this name or this code, in capitals or not.
    pub fn named(name: impl ToString) -> Option<Self> {
        Furniture.class_named(name)
    }

    /// The ones whose name has these words, or whose code begins so, 100 at most.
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

    /// The states it has pictures for, from the first to the last. It is empty until the client has its pictures.
    pub fn states(&self) -> Vec<i32> {
        Furniture.states(&self.code)
    }

    /// Shows one in the room that only you see and nobody can touch. It goes away with `remove_ghosts`, when you leave
    /// the room or when the plugin stops. One of the wall hangs on the wall behind the tile: on the left one when it looks to
    /// the `East`, and on the right one to the `South`. `ghost` also chooses its height and how it is seen.
    pub fn show_ghost(&self, tile: impl Into<Tile>, direction: Direction, state: i32) {
        crate::api::Scenery.show_ghost(&self.code, tile, direction, state);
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
    /// The number of what it draws: off or on, the side of a dice, how a water joins the ones around it… The state that the wired
    /// read and change can be another number: `furni.wired_value("@state")`.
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

    /// Where it is, on the floor or on a wall.
    pub fn spot(&self) -> Option<FurniSpot> {
        Furniture.spot(self.id)
    }

    /// Moves it, when you have rights: one of the floor to a tile, `furni.move_to((4, 7))`, and one of the wall to a `WallSpot`. It
    /// does nothing with a place of the other kind.
    #[track_caller]
    pub fn move_to(&self, spot: impl Into<FurniSpot>) {
        match spot.into() {
            FurniSpot::Floor(tile) => Furniture.move_to(self.id, tile, self.direction),
            FurniSpot::Wall(spot) => Furniture.move_on_wall(self.id, spot),
        }
    }

    /// Turns it to the next direction, when you have rights.
    #[track_caller]
    pub fn turn(&self) {
        Furniture.turn(self.id);
    }

    /// The colours it can be painted with. It is empty when it cannot change its colour.
    pub fn palette(&self) -> Vec<Color> {
        Furniture.palette(self.id)
    }

    /// The colour it is painted with, when it is one that can change it.
    pub fn color(&self) -> Option<Color> {
        Furniture.color(self.id)
    }

    /// Paints it with a colour of its palette, when you have rights. It does nothing with any other colour.
    #[track_caller]
    pub fn recolor(&self, color: Color) {
        Furniture.recolor(self.id, color);
    }

    /// Paints together all the furni of the room that are like it, also those placed for something else: to paint only some of them, use
    /// `recolor` with each one.
    #[track_caller]
    pub fn recolor_alike(&self, alike: Alike, color: Color) {
        Furniture.recolor_alike(self.id, alike, color);
    }

    /// Gives it its height, from 0 to 80, when it is a stacking or walking tile and you may. What is left on it stays at that height.
    #[track_caller]
    pub fn set_stack_height(&self, height: f32) {
        Furniture.set_stack_height(self.id, height);
    }

    /// Whether it is of the Builders Club.
    pub fn is_lent(&self) -> bool {
        !self.id.on_wall && self.id.number >= FIRST_LENT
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
