use serde::{Deserialize, Serialize};

use crate::api::Scenery;
use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Direction, FurniClass, Paint};

/// A furni that is not there: only you see it and nobody can touch it. `class.ghost(tile)` begins one and `show` puts it in the
/// room.
///
/// It goes away when you leave the room or when the plugin stops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ghost {
    #[doc(hidden)]
    pub code: String,
    #[doc(hidden)]
    pub tile: Tile,
    #[doc(hidden)]
    pub direction: Direction,
    #[doc(hidden)]
    pub state: i32,
    #[doc(hidden)]
    pub height: Option<f32>,
    #[doc(hidden)]
    pub paint: Paint,
}

impl Ghost {
    /// One with this code, on this tile and looking to the `South`. One of the wall hangs on the wall behind the tile.
    pub fn new(code: impl ToString, tile: impl Into<Tile>) -> Self {
        Self { code: code.to_string(), tile: tile.into(), direction: Direction::South, state: 0, height: None, paint: Paint::new() }
    }

    /// Where it looks. One of the wall hangs on the left wall when it looks to the `East`, and on the right one to the `South`.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Its state, such as on or open.
    pub fn state(mut self, state: i32) -> Self {
        self.state = state;
        self
    }

    /// How high it is, in tiles, like the height of a `Furni`. Without it, it stands on what there is on the tile. Not for the
    /// ones of the wall.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// How solid it is, from 0 (it cannot be seen) to 100.
    pub fn opacity(self, percent: u8) -> Self {
        self.paint(Paint::new().opacity(percent))
    }

    /// Seen as through a glass of this colour.
    pub fn tint(self, color: Color) -> Self {
        self.paint(Paint::new().tint(color))
    }

    /// With a line of this colour around it.
    pub fn outline(self, color: Color) -> Self {
        self.paint(Paint::new().outline(color))
    }

    /// Painted like this. What the paint does not say stays as it was.
    pub fn paint(mut self, paint: Paint) -> Self {
        self.paint = self.paint.over(paint);
        self
    }

    /// Puts it in the room. What it gives back moves it, changes it or takes it away.
    pub fn show(&self) -> GhostId {
        Scenery.place_ghost(self)
    }
}

/// A ghost that is in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GhostId(#[doc(hidden)] pub u32);

impl GhostId {
    /// Makes it like this other one, also in another place.
    pub fn change(self, ghost: &Ghost) {
        Scenery.change_ghost(self, ghost);
    }

    /// Takes it away.
    pub fn remove(self) {
        Scenery.remove_ghost(self);
    }
}

impl FurniClass {
    /// Begins one that only you see: `class.ghost(tile).height(1.5).opacity(50).outline(Color::GREEN).show()`.
    pub fn ghost(&self, tile: impl Into<Tile>) -> Ghost {
        Ghost::new(&self.code, tile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_paint_of_a_ghost_joins_the_others() {
        let ghost = Ghost::new("chair", (3, 4)).height(1.5).opacity(50).outline(Color::GREEN).tint(Color::RED);
        assert_eq!((ghost.tile, ghost.height), (Tile { x: 3, y: 4 }, Some(1.5)));
        assert_eq!(ghost.paint, Paint::new().opacity(50).outline(Color::GREEN).tint(Color::RED));
    }
}
