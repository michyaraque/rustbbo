use crate::objects::Tile;
use crate::room::{Direction, Furni, FurniClass, FurniId, FurniShape, Photo};

/// The furni of the room.
#[plugin_macros::calls(Furniture)]
pub trait FurnitureHost {
    /// Every furni of the room, on the floor and on the walls.
    fn all(&mut self) -> Vec<Furni>;

    /// The furni of the room with this name or this code, in capitals or not.
    fn named(&mut self, name: &str) -> Vec<Furni>;

    /// The furni of the floor at this distance of a tile or less. With 0, the ones on the tile.
    fn near(&mut self, tile: Tile, distance: i32) -> Vec<Furni>;

    /// The one that is selected.
    fn selected(&mut self) -> Option<Furni>;

    /// The one under the pointer.
    fn under_pointer(&mut self) -> Option<Furni>;

    /// One of them by its id.
    fn with_id(&mut self, id: FurniId) -> Option<Furni>;

    /// The ones with this code. `class.in_room()` does the same.
    fn of_class(&mut self, code: &str) -> Vec<Furni>;

    /// A kind of furni of the hotel by its name or its code. `FurniClass::named("…")` does the same.
    fn class_named(&mut self, name: &str) -> Option<FurniClass>;

    /// The kinds of furni whose name has these words, 100 at most. `FurniClass::search("…")` does the same.
    fn search_classes(&mut self, words: &str) -> Vec<FurniClass>;

    /// The photo that one of the wall shows. `furni.photo()` does the same.
    fn photo(&mut self, id: FurniId) -> Option<Photo>;

    /// Uses one, like a double click. `furni.use_it()` does the same.
    #[needs(Furni)]
    fn use_it(&mut self, id: FurniId);

    /// Clicks one. `furni.click()` does the same.
    #[needs(Click)]
    fn click(&mut self, id: FurniId);

    /// Moves one to a tile. `furni.move_to(tile)` does the same.
    #[needs(Furni)]
    fn move_to(&mut self, id: FurniId, tile: Tile, direction: Direction);

    /// Turns one to its next direction. `furni.turn()` does the same.
    #[needs(Furni)]
    fn turn(&mut self, id: FurniId);

    /// Picks one up. `furni.pick_up()` does the same.
    #[needs(Furni)]
    fn pick_up(&mut self, id: FurniId);

    /// How high a kind of furni is and where it can look, by its code. `class.shape()` does the same.
    fn shape(&mut self, code: &str) -> Option<FurniShape>;
}
