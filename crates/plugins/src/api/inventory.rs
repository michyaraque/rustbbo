use crate::belongings::{Belongings, Carried, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use crate::objects::Tile;
use crate::room::{Direction, FurniClass, FurniLook};

/// What you have. Each part is asked to the hotel the first time you want it: until it arrives the list is empty.
#[plugin_macros::calls(Inventory)]
pub trait InventoryHost {
    /// Whether a part has already arrived. The event `inventory_loaded` says when.
    #[needs(Inventory)]
    fn is_loaded(&mut self, part: Belongings) -> bool;

    /// Your furni.
    #[needs(Inventory)]
    fn furni(&mut self) -> Vec<OwnedFurni>;

    /// Your furni by kinds, with how many you have of each one: `for kind in Inventory.kinds() { … }`. They go by their name.
    #[needs(Inventory)]
    fn kinds(&mut self) -> Vec<OwnedKind>;

    /// The first furni with this name or class.
    #[needs(Inventory)]
    fn find(&mut self, name: &str) -> Option<OwnedFurni>;

    /// How many furni you have with this name or class.
    #[needs(Inventory)]
    fn count(&mut self, name: &str) -> u32;

    /// Your badges.
    #[needs(Inventory)]
    fn badges(&mut self) -> Vec<OwnedBadge>;

    /// Your bots.
    #[needs(Inventory)]
    fn bots(&mut self) -> Vec<OwnedBot>;

    /// Your pets.
    #[needs(Inventory)]
    fn pets(&mut self) -> Vec<OwnedPet>;

    /// Takes a furni with the pointer, to choose where it goes. `furni.place()` does the same.
    #[needs(UseInventory)]
    fn place(&mut self, furni: i32);

    /// Puts a furni on a tile of the room. `furni.place_at((4, 7))` does the same.
    #[needs(UseInventory)]
    fn place_at(&mut self, furni: i32, tile: Tile);

    /// Puts a bot on a tile of the room. `bot.place_at((4, 7))` does the same.
    #[needs(UseInventory)]
    fn place_bot(&mut self, bot: i32, tile: Tile);

    /// Puts a pet on a tile of the room. `pet.place_at((4, 7))` does the same.
    #[needs(UseInventory)]
    fn place_pet(&mut self, pet: i32, tile: Tile);

    /// Wears these badges, by their code, and takes off the others.
    #[needs(UseInventory)]
    fn wear_badges(&mut self, codes: &[String]);

    /// What goes with the pointer now, to be placed in the room.
    #[needs(Inventory)]
    fn carried(&mut self) -> Option<Carried>;

    /// Takes a furni with this name or class with the pointer. When it is placed the next one like it is taken, until there are no
    /// more or the player presses Escape.
    #[needs(UseInventory)]
    fn place_many(&mut self, name: &str);

    /// Whether the Builders Club lends the furni with this name or class, and you can place it in this room.
    fn is_lent(&mut self, name: &str) -> bool;

    /// The furni of the Builders Club whose name has these words, or whose code begins so, 100 at most. `is_lent` says whether you can
    /// place one here.
    fn search_lent(&mut self, words: &str) -> Vec<FurniClass>;

    /// Takes a furni of the Builders Club with this name or class with the pointer, to choose where it goes.
    #[needs(UseInventory)]
    fn place_lent(&mut self, name: &str);

    /// The same as `place_lent`, but when it is placed another one is taken, until the player presses Escape.
    #[needs(UseInventory)]
    fn place_many_lent(&mut self, name: &str);

    /// Leaves what goes with the pointer.
    #[needs(UseInventory)]
    fn stop_placing(&mut self);

    /// Puts a furni on a tile of the room, looking there. `furni.place_looking((4, 7), Direction::East)` does the same.
    #[needs(UseInventory)]
    fn place_looking(&mut self, furni: i32, tile: Tile, direction: Direction);

    /// Puts a furni of the Builders Club with this name or class on a tile of the room. It looks to the `North` when the look does not
    /// say it, and the hotel gives it its own state.
    #[needs(UseInventory)]
    fn place_lent_at(&mut self, name: &str, tile: Tile, look: FurniLook);
}
