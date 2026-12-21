use super::{FLOOR_ITEM, Inventory, LANDSCAPE, WALL_PAPER};
use crate::host::{Ctx, Placement};
use crate::modules::game_furni::widget::OwnedItem;
use crate::session::unseen::UnseenCategory;

fn forget_unseen(ctx: &mut Ctx, category: UnseenCategory, id: i32) {
    if ctx.state.unseen.remove(category, id) && ctx.state.unseen.count(category) == 0 {
        ctx.send("ResetUnseenItems", |w| {
            w.int(category.id());
        });
    }
}

impl Inventory {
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
