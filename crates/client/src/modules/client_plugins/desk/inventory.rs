use plugins::api::InventoryHost;
use plugins::belongings::{Belongings, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use plugins::objects::Tile;
use proto::messages::{MAX_WORN_BADGES, write_activated_badges};

use super::Desk;
use crate::host::{Ctx, Event, State};
use crate::modules::client_plugins::records::inventory::Inventory;
use crate::modules::game_furni::widget::OwnedItem;

const NORTH: i32 = 0;

impl Desk<'_, '_> {
    /// Reads a part of the inventory, asking the hotel for it the first time.
    fn owned<T: Default>(&mut self, part: Belongings, read: impl FnOnce(&Inventory, &State) -> T) -> T {
        let now = self.ctx.time();
        let mut records = self.kept.records.borrow_mut();
        let Some(inventory) = records.inventory.as_mut() else { return T::default() };
        if inventory.wants(part, now) {
            ask_for(self.ctx, part);
        }
        read(inventory, self.ctx.state)
    }
}

fn ask_for(ctx: &mut Ctx, part: Belongings) {
    match part {
        Belongings::Furni if ctx.state.room.is_none() => ctx.send("RequestFurniInventoryWhenNotInRoom", |_| {}),
        Belongings::Furni => ctx.send("RequestFurniInventory", |_| {}),
        Belongings::Badges => {
            ctx.send("GetBadges", |_| {});
            if let Some(id) = ctx.state.me.as_ref().map(|me| me.id) {
                ctx.send("GetSelectedBadges", |w| {
                    w.int(id);
                });
            }
        }
        Belongings::Bots => ctx.send("GetBotInventory", |_| {}),
        Belongings::Pets => ctx.send("GetPetInventory", |_| {}),
        _ => {}
    }
}

impl InventoryHost for Desk<'_, '_> {
    fn is_loaded(&mut self, part: Belongings) -> bool {
        self.owned(part, |inventory, _| inventory.is_loaded(part))
    }

    fn furni(&mut self) -> Vec<OwnedFurni> {
        self.owned(Belongings::Furni, Inventory::furni)
    }

    fn kinds(&mut self) -> Vec<OwnedKind> {
        self.owned(Belongings::Furni, Inventory::kinds)
    }

    fn find(&mut self, name: &str) -> Option<OwnedFurni> {
        self.owned(Belongings::Furni, |inventory, state| inventory.find(state, name))
    }

    fn count(&mut self, name: &str) -> u32 {
        self.owned(Belongings::Furni, |inventory, state| inventory.count(state, name) as u32)
    }

    fn badges(&mut self) -> Vec<OwnedBadge> {
        self.owned(Belongings::Badges, Inventory::badges)
    }

    fn bots(&mut self) -> Vec<OwnedBot> {
        self.owned(Belongings::Bots, |inventory, _| inventory.bots())
    }

    fn pets(&mut self) -> Vec<OwnedPet> {
        self.owned(Belongings::Pets, Inventory::pets)
    }

    fn place(&mut self, furni: i32) {
        let is_wall = self.owned(Belongings::Furni, |inventory, _| inventory.is_wall(furni));
        if let Some(is_wall) = is_wall {
            self.ctx.emit(Event::PlaceOwnedItem(if is_wall { OwnedItem::Wall(furni) } else { OwnedItem::Floor(-furni) }));
        }
    }

    fn place_at(&mut self, furni: i32, tile: Tile) {
        if self.owned(Belongings::Furni, |inventory, _| inventory.is_wall(furni)) == Some(false) {
            self.ctx.send("PlaceObject", |w| {
                w.str(&format!("{furni} {} {} {NORTH}", tile.x, tile.y));
            });
        }
    }

    fn place_bot(&mut self, bot: i32, tile: Tile) {
        self.ctx.send("PlaceBot", |w| {
            w.int(bot).int(tile.x).int(tile.y);
        });
    }

    fn place_pet(&mut self, pet: i32, tile: Tile) {
        self.ctx.send("PlacePet", |w| {
            w.int(pet).int(tile.x).int(tile.y);
        });
    }

    fn wear_badges(&mut self, codes: &[String]) {
        let codes: Vec<&str> = codes.iter().map(String::as_str).take(MAX_WORN_BADGES).collect();
        self.ctx.send("SetActivatedBadges", |w| write_activated_badges(w, &codes));
    }
}
