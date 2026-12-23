use super::view::{Category, InventoryView};
use super::{Inventory, by_room, unseen};
use crate::host::Ctx;

const LINK_ID: &str = "inventory";
const LINK_OPEN: &str = "open";
const PAGE_BUTTON: &str = "page_button";

impl Inventory {
    pub(super) fn request(&mut self, ctx: &mut Ctx) {
        let composer = if ctx.state.room.is_some() { "RequestFurniInventory" } else { "RequestFurniInventoryWhenNotInRoom" };
        ctx.send(composer, |_| {});
        self.requested = true;
        self.outdated = false;
    }

    pub(super) fn request_missing(&mut self, ctx: &mut Ctx) {
        if (!self.loaded || self.outdated) && !self.requested {
            self.request(ctx);
        }
    }

    pub(super) fn load_again(&mut self, ctx: &mut Ctx) {
        self.outdated = true;
        if self.visible {
            self.request(ctx);
        }
        self.request_tokens_again(ctx);
    }

    pub(super) fn reset_unseen(&mut self, ctx: &mut Ctx, category: Category) {
        let Some(unseen) = unseen::category(category) else { return };
        match category {
            Category::Furni => self.unseen.reset(&self.items),
            Category::Badges => self.badges.reset_unseen(),
            _ => {}
        }
        if ctx.state.unseen.reset_category(unseen) {
            ctx.send("ResetUnseenItems", |w| {
                w.int(unseen.id());
            });
        }
    }

    pub(super) fn hide(&mut self, ctx: &mut Ctx) {
        if self.visible && self.view.is_some() {
            self.reset_unseen(ctx, self.current());
        }
        self.visible = false;
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx) {
        if self.visible {
            self.hide(ctx);
            return;
        }
        self.visible = true;
        self.request_missing(ctx);
        if self.current() == Category::Rooms {
            self.request_rooms(ctx);
        }
    }

    pub(super) fn link(&mut self, ctx: &mut Ctx, link: &str) {
        let Some(category) = linked_category(link) else { return };
        if category == Category::Rooms && !by_room::enabled(ctx) {
            return;
        }
        let opening = !self.visible;
        if opening {
            self.toggle(ctx);
            self.ensure_view(ctx);
            self.popup = None;
        }
        if opening || self.current() != category {
            self.show_category(ctx, category);
        }
    }

    pub(super) fn show_category(&mut self, ctx: &mut Ctx, category: Category) {
        if category == Category::Bots && !Self::bots_enabled(ctx) {
            return;
        }
        if category == Category::Rooms && !by_room::enabled(ctx) {
            return;
        }
        self.category = Some(category);
        self.popup = None;
        if let Some(view) = self.view.as_mut() {
            view.show_category(category);
        }
        match category {
            Category::Rooms => self.show_rooms(ctx),
            Category::Collectibles => {
                self.request_tokens(ctx);
                self.refresh_tokens(ctx);
            }
            Category::Badges if !self.badges.loaded && !self.badges.requested => {
                self.badges.requested = true;
                ctx.send("GetBadges", |_| {});
            }
            Category::Pets if !self.pets.loaded => {
                if self.pets.request() {
                    ctx.send("GetPetInventory", |_| {});
                }
                ctx.send("GetPetHolidayCreditValue", |_| {});
            }
            Category::Bots if !self.bots.loaded => ctx.send("GetBotInventory", |_| {}),
            _ => {}
        }
        self.rebuild_thumbs();
        self.refresh_pets(ctx);
        self.refresh_bots(ctx);
        self.refresh_badges(ctx);
    }

    pub(super) fn ensure_view(&mut self, ctx: &mut Ctx) {
        if self.view.is_some() {
            return;
        }
        let (Some(boot), Some(overlays)) = (ctx.state.boot.clone(), ctx.state.overlays()) else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let page = state.views.root(PAGE_BUTTON, ui, &boot.gamedata.texts, &mut state.text, &[]).unwrap_or_default();
        let mut view = InventoryView::new(
            ui.inventory.root.clone(),
            ui.inventory_thumb.root.clone(),
            page,
            ui.chests.overlay.root.clone(),
            overlays,
            Self::bots_enabled(ctx),
        );
        view.window.center(ctx.state.screen.size());
        self.view = Some(view);
        self.populate_furni_filters(ctx);
        self.prepare_rooms(ctx);
        self.populate_badge_filters(ctx);
        self.rebuild_thumbs();
        self.refresh_pets(ctx);
        self.refresh_bots(ctx);
    }
}

pub(super) fn linked_category(link: &str) -> Option<Category> {
    let mut parts = link.split('/');
    if parts.next() != Some(LINK_ID) || parts.next() != Some(LINK_OPEN) {
        return None;
    }
    Category::from_name(parts.next().unwrap_or(Category::Furni.name()))
}
