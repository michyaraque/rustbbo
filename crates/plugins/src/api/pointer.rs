use crate::objects::Tile;
use crate::room::{Held, Target};

/// The pointer of the mouse.
#[plugin_macros::calls(Pointer)]
pub trait PointerHost {
    /// What is under it.
    #[needs(Users)]
    fn target(&mut self) -> Target;

    /// The tile under it, when it is over the floor.
    fn tile(&mut self) -> Option<Tile>;

    /// The keys that are held now: Ctrl, Alt and Shift.
    fn held(&mut self) -> Held;

    /// Clicks a tile, like you would. `tile.click()` does the same.
    #[needs(Click)]
    fn click_tile(&mut self, tile: Tile);
}

impl Tile {
    /// Clicks it, like you would.
    #[track_caller]
    pub fn click(self) {
        Pointer.click_tile(self);
    }

    /// Walks to it.
    #[track_caller]
    pub fn walk_to(self) {
        crate::api::Me.walk(self);
    }

    /// How many steps there are to another tile, when nothing is in the way.
    pub fn distance_to(self, other: impl Into<Self>) -> i32 {
        let other = other.into();
        (self.x - other.x).abs().max((self.y - other.y).abs())
    }
}
