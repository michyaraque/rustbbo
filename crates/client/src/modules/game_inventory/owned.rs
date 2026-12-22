use ahash::AHashMap;

use super::model::Group;
use super::view::Category;
use super::{FLOOR_ITEM, Inventory, LANDSCAPE, WALL_PAPER};
use crate::host::{Ctx, Event, Placement};
use crate::modules::game_furni::widget::OwnedItem;
use crate::modules::game_pet::PetRequest;
use crate::session::owned_furni::{FurniKind, OwnedFurni};
use crate::session::unseen::UnseenCategory;

fn forget_unseen(ctx: &mut Ctx, category: UnseenCategory, id: i32) {
    if ctx.state.unseen.remove(category, id) && ctx.state.unseen.count(category) == 0 {
        ctx.send("ResetUnseenItems", |w| {
            w.int(category.id());
        });
    }
}

pub(super) fn list(groups: &[Group]) -> OwnedFurni {
    let mut items: AHashMap<FurniKind, Vec<i32>> = AHashMap::new();
    for group in groups {
        let kind = FurniKind { type_id: group.type_id, wall: group.wall };
        items.entry(kind).or_insert_with(|| group.items.iter().filter(|item| !item.rented()).map(|item| item.id).collect());
    }
    OwnedFurni::Listed(items)
}

const USED_ON_PETS: [i32; 5] = [13, 14, 15, 16, 20];

impl Inventory {
    pub(super) fn share_owned(&mut self, ctx: &mut Ctx) {
        if !matches!(ctx.state.owned_furni, OwnedFurni::Awaited) {
            return;
        }
        self.request_missing(ctx);
        if self.loaded && !self.outdated && !self.requested {
            ctx.state.owned_furni = list(&self.groups);
        }
    }

    pub(super) fn show_owned(&mut self, ctx: &mut Ctx, item: OwnedItem) {
        let (owned, category) = match item {
            OwnedItem::Floor(id) => (self.items.iter().any(|item| item.id == -id), Category::Furni),
            OwnedItem::Wall(id) => (self.items.iter().any(|item| item.id == id), Category::Furni),
            OwnedItem::Pet(id) => (self.pets.get(id).is_some(), Category::Pets),
        };
        if !owned {
            return;
        }
        if !self.visible {
            self.toggle(ctx);
            self.ensure_view(ctx);
        } else if self.current() == category {
            return self.hide(ctx);
        }
        self.show_category(ctx, category);
    }

    pub(super) fn is_used_on_pets(&self) -> bool {
        self.groups.get(self.selected).is_some_and(|group| !group.wall && USED_ON_PETS.contains(&group.category))
    }

    pub(super) fn use_selected(&mut self, ctx: &mut Ctx) {
        let Some(item) = self.groups.get(self.selected).map(|group| group.peek()) else { return };
        ctx.emit(Event::Pet(PetRequest::UseOwnedFurni { item_id: item.ref_id, type_id: item.type_id }));
    }

    pub(super) fn place_owned(&mut self, ctx: &mut Ctx, item: OwnedItem) {
        match item {
            OwnedItem::Floor(id) => {
                self.start_single_placement(ctx, -id);
            }
            OwnedItem::Wall(id) => {
                if self.start_single_placement(ctx, id) {
                    forget_unseen(ctx, UnseenCategory::OwnedFurni, id);
                }
            }
            OwnedItem::Pet(id) => {
                if self.place_pet(ctx, id, false) {
                    forget_unseen(ctx, UnseenCategory::Pet, id);
                }
            }
        }
    }

    fn start_single_placement(&mut self, ctx: &mut Ctx, id: i32) -> bool {
        let Some(item) = self.items.iter().find(|item| item.id == id) else { return false };
        if matches!(item.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE) || ctx.state.room.is_none() {
            return false;
        }
        ctx.state.placing = Some(Placement::Inventory { item: item.id, type_id: item.type_id, wall: item.wall, extra: item.extra });
        self.single_placement = true;
        true
    }
}
