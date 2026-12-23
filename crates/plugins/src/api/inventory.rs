use crate::belongings::{Belongings, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use crate::objects::Tile;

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
}
