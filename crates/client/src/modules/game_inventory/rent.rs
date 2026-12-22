use assets::gamedata::FurniType;
use proto::messages::InventoryItem;

use super::Inventory;
use super::view::{BUY_RENTED, Category, EXTEND_RENT};
use crate::host::{Ctx, Event};
use crate::session::rent::{RentOrder, RentRequest, RentedItem};

fn furni<'a>(ctx: &'a Ctx, item: &InventoryItem) -> Option<&'a FurniType> {
    let furnidata = &ctx.state.boot.as_ref()?.gamedata.furnidata;
    if item.wall { furnidata.wall(item.type_id) } else { furnidata.floor(item.type_id) }
}

impl Inventory {
    fn rented_item(&self) -> Option<&InventoryItem> {
        self.groups.get(self.selected).filter(|_| self.loaded).map(|group| group.peek()).filter(|item| item.rented())
    }

    pub(super) fn sync_rent_buttons(&mut self, ctx: &Ctx) {
        let usable = ctx.state.room.is_some() && !self.trading.sub_view && !self.wired.sub_view;
        let item = self.rented_item().filter(|_| usable);
        let furni = item.and_then(|item| furni(ctx, item));
        let (extend, buyout) = (furni.is_some_and(|furni| furni.rent_buyout), furni.is_some_and(|furni| furni.buyout));
        if let Some(view) = self.view.as_mut() {
            view.show_in(Category::Furni, EXTEND_RENT, extend);
            view.show_in(Category::Furni, BUY_RENTED, buyout);
        }
    }

    pub(super) fn rent_selected(&self, ctx: &mut Ctx, request: RentRequest) {
        if let Some(item) = self.rented_item() {
            let order = RentOrder { item: RentedItem::Stored(item.id), type_id: item.type_id, wall: item.wall, request };
            ctx.emit(Event::RentConfirmation(order));
        }
    }
}
