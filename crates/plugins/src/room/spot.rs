use serde::{Deserialize, Serialize};

use crate::objects::Tile;

choices! {
    /// One of the two walls that are seen at a tile.
    WallSide {
        /// The one on the left of the screen.
        Left,
        /// The one on the right of the screen.
        Right,
    }
}

/// A place on a wall, with the numbers the hotel uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WallSpot {
    /// The tile behind the wall.
    pub tile: Tile,
    /// Which of its walls.
    pub side: WallSide,
    /// How many pixels to the right it is in that tile of the wall, from 0 to 32.
    pub across: i32,
    /// How many pixels down it is. It can be under 0.
    pub down: i32,
}

/// Where a furni is, on the floor or on a wall: `furni.spot()` says it, and `furni.move_to(spot)` takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FurniSpot {
    /// On this tile of the floor.
    Floor(Tile),
    /// On a wall.
    Wall(WallSpot),
}

impl FurniSpot {
    /// Its tile: the one it is on, or the one behind its wall.
    pub fn tile(self) -> Tile {
        match self {
            Self::Floor(tile) | Self::Wall(WallSpot { tile, .. }) => tile,
        }
    }
}

impl From<Tile> for FurniSpot {
    fn from(tile: Tile) -> Self {
        Self::Floor(tile)
    }
}

impl From<&Tile> for FurniSpot {
    fn from(tile: &Tile) -> Self {
        Self::Floor(*tile)
    }
}

impl From<(i32, i32)> for FurniSpot {
    fn from(tile: (i32, i32)) -> Self {
        Self::Floor(tile.into())
    }
}

impl From<WallSpot> for FurniSpot {
    fn from(spot: WallSpot) -> Self {
        Self::Wall(spot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_kinds_of_places_have_a_tile() {
        let wall = WallSpot { tile: (2, 0).into(), side: WallSide::Right, across: 8, down: 40 };
        assert_eq!((FurniSpot::from((4, 7)).tile(), FurniSpot::from(wall).tile()), ((4, 7).into(), (2, 0).into()));
    }
}
