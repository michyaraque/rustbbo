use assets::gamedata::FurniType;
use proto::messages::InventoryItem;
use ui::skin::State as Look;

use super::Inventory;
use super::view::{BUY_RENTED, Category, EXTEND_RENT, GOTO_ROOM, PLACE_BUTTON};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event};
use crate::session::rent::{RentOrder, RentRequest, RentedItem};

fn furni<'a>(ctx: &'a Ctx, item: &InventoryItem) -> Option<&'a FurniType> {
    let furnidata = &ctx.state.boot.as_ref()?.gamedata.furnidata;
    if item.wall { furnidata.wall(item.type_id) } else { furnidata.floor(item.type_id) }
}

pub fn is_placed(item: &InventoryItem) -> bool {
    item.flat_id > -1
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
        let placed = self.groups.get(self.selected).is_some_and(|group| is_placed(group.peek()));
        if let Some(view) = self.view.as_mut() {
            view.show_in(Category::Furni, GOTO_ROOM, placed);
            if let Some(button) = view.tab_node_mut(Category::Furni, PLACE_BUTTON)
                && usable != (button.state != Look::Disabled)
            {
                button.state = if usable { Look::Default } else { Look::Disabled };
            }
            view.show_in(Category::Furni, EXTEND_RENT, extend);
            view.show_in(Category::Furni, BUY_RENTED, buyout);
        }
    }

    pub(super) fn go_to_item(&mut self, ctx: &mut Ctx) {
        let Some(item) = self.groups.get(self.selected).map(|group| group.peek()).filter(|item| is_placed(item)) else { return };
        let (room_id, id) = (item.flat_id, item.id.abs());
        self.awaited = Some(if item.wall { Target::WallItem(id) } else { Target::Furni(id) });
        ctx.emit(Event::RoomSessionStarted { room_id });
        ctx.send("OpenFlatConnection", |w| {
            w.int(room_id).str("").int(-1);
        });
    }

    pub(super) fn show_awaited_item(&mut self, ctx: &mut Ctx) {
        if let Some(target) = self.awaited.take() {
            ctx.state.selected = Some(target);
            ctx.emit(Event::Selected(Some(target)));
        }
    }

    pub(super) fn rent_selected(&self, ctx: &mut Ctx, request: RentRequest) {
        if let Some(item) = self.rented_item() {
            let order = RentOrder { item: RentedItem::Stored(item.id), type_id: item.type_id, wall: item.wall, request };
            ctx.emit(Event::RentConfirmation(order));
        }
    }
}
