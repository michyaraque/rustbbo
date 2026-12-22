use super::view::{Category, Click, Menu, classify};
use super::{FLOOR_ITEM, Inventory, LANDSCAPE, NAME, WALL_PAPER, badges_ui, by_room, collectibles, furni_ui, pets_ui, trading};
use crate::host::{Ctx, Event, Focus};
use crate::windows::drop_list;

const SHOP_LINK: &str = "catalog/open";

impl Inventory {
    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.selling_press(ctx, x, y) || self.popup.as_ref().is_some_and(|(_, p)| p.contains(x, y)) {
            return;
        }
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Select(i)) => {
                self.select_group(i);
                self.pressed = Some(i);
                self.rebuild_thumbs();
            }
            Some(Click::Preview)
                if !self.groups.get(self.selected).is_some_and(|g| matches!(g.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE)) =>
            {
                self.place(ctx)
            }
            Some(Click::Pet(id)) => {
                self.pets.selected = Some(id);
                self.pets.pressed = Some(id);
                self.refresh_pets(ctx);
            }
            Some(Click::PetPreview) => {
                if let Some(id) = self.pets.selected {
                    self.place_pet(ctx, id, false);
                }
            }
            Some(Click::Bot(id)) => {
                self.bots.selected = Some(id);
                self.bots.pressed = Some(id);
                self.refresh_bots(ctx);
            }
            Some(Click::BotPreview) => {
                if let Some(id) = self.bots.selected {
                    self.place_bot(ctx, id);
                }
            }
            _ => {}
        }
    }

    fn pick_popup(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some((menu, popup)) = self.popup.take() else { return false };
        let picked = crate::windows::dropdown::picked(&popup, x, y);
        if let Some(index) = picked
            && self.view.as_mut().is_some_and(|v| v.select(menu, index))
        {
            self.menu_selected(ctx, menu);
        }
        popup.contains(x, y)
    }

    fn open_menu(&mut self, ctx: &mut Ctx, menu: Menu) {
        let (Some(view), Some(boot)) = (self.view.as_ref(), ctx.state.boot.clone()) else { return };
        if !view.menu_enabled(menu) {
            return;
        }
        let (Some(node), Some(rect)) = (view.menu(menu), view.menu_rect(menu)) else { return };
        let popup = drop_list(&boot.content.ui, &mut ctx.state.text, node, rect, ui::dropmenu::selection(node), ctx.state.ui.desktop);
        self.popup = Some((menu, popup));
    }

    fn menu_selected(&mut self, ctx: &mut Ctx, menu: Menu) {
        match menu.category() {
            Category::Pets => self.pet_menu_selected(ctx, menu),
            Category::Rooms => self.filter_rooms(ctx),
            Category::Badges => self.badge_menu_selected(ctx),
            Category::Collectibles => self.filter_tokens(ctx),
            _ => self.furni_menu_selected(ctx, menu),
        }
    }

    fn focus_filter(&mut self, ctx: &mut Ctx, category: Category) {
        let (field, text) = match category {
            Category::Pets => (pets_ui::FILTER_FIELD, self.pets.text.clone()),
            Category::Badges => (badges_ui::FILTER_FIELD, self.badges.filter.text.clone()),
            Category::Rooms => (by_room::FILTER_FIELD, self.by_room.typed().to_string()),
            Category::Collectibles => (collectibles::FILTER_FIELD, self.tokens.typed().to_string()),
            _ => (furni_ui::FILTER_FIELD, self.furni_text.clone()),
        };
        ctx.state.focus = Some(Focus::new(NAME, field, text));
    }

    fn clear_filter(&mut self, ctx: &mut Ctx, category: Category) {
        ctx.state.focus = None;
        match category {
            Category::Pets => {
                self.pets.text.clear();
                self.refresh_pets(ctx);
            }
            Category::Rooms => self.type_room_filter(ctx, ""),
            Category::Badges => {
                self.badges.filter.text.clear();
                self.refresh_badges(ctx);
            }
            Category::Collectibles => {
                self.type_token_filter("");
                self.filter_tokens(ctx);
            }
            _ => {
                self.furni_text.clear();
                self.apply_furni_filter(ctx);
            }
        }
    }

    pub(super) fn filter_key(&mut self, ctx: &mut Ctx, focus: &Focus, submitted: bool) {
        let text = if submitted { focus.text.clone() } else { String::new() };
        match focus.field {
            pets_ui::FILTER_FIELD => {
                self.pets.text = text;
                self.refresh_pets(ctx);
            }
            furni_ui::FILTER_FIELD => {
                self.furni_text = text;
                self.apply_furni_filter(ctx);
            }
            badges_ui::FILTER_FIELD => {
                self.badges.filter.text = text;
                self.refresh_badges(ctx);
            }
            by_room::FILTER_FIELD => self.type_room_filter(ctx, &text),
            trading::COUNT_FIELD => self.trade_count_typed(focus, submitted),
            collectibles::FILTER_FIELD => {
                self.type_token_filter(&focus.text);
                if submitted {
                    self.filter_tokens(ctx);
                }
            }
            collectibles::COUNT_FIELD => self.type_token_count(&focus.text),
            _ => {}
        }
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.holiday_click(ctx, x, y) || self.selling_click(ctx, x, y) || self.pick_popup(ctx, x, y) || self.trade_click(ctx, x, y) {
            return;
        }
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => self.hide(ctx),
            Some(Click::OpenShop) => ctx.emit(Event::ClientLink(SHOP_LINK.into())),
            Some(Click::Select(i)) => {
                self.select_group(i);
                self.rebuild_thumbs();
            }
            Some(Click::Page(page)) => self.show_page(page),
            Some(Click::BadgePage(page)) => self.show_badge_page(ctx, page),
            Some(Click::Room(click)) => self.click_room(ctx, click),
            Some(Click::Token(index)) => self.select_token(ctx, index),
            Some(Click::TokenPage(page)) => self.show_token_page(ctx, page),
            Some(Click::OfferTokens) => self.offer_tokens(ctx),
            Some(Click::TokenCount) => self.focus_token_count(ctx),
            Some(Click::Place) if ctx.state.room.is_none() => {}
            Some(Click::Place | Click::Preview) => self.place(ctx),
            Some(Click::NextItem) => self.show_next_item(),
            Some(Click::ViewItem) => self.view_photo(ctx),
            Some(Click::Use) => self.use_selected(ctx),
            Some(Click::GoToItem) => self.go_to_item(ctx),
            Some(Click::Rent(request)) => self.rent_selected(ctx, request),
            Some(Click::Sell) => {
                if self.sell_allowed(ctx) {
                    self.sell_selected(ctx);
                }
            }
            Some(Click::Tab(category)) => {
                if category != self.current() {
                    self.reset_unseen(ctx, self.current());
                }
                self.show_category(ctx, category);
            }
            Some(Click::Menu(menu)) => self.open_menu(ctx, menu),
            Some(Click::Filter(category)) => self.focus_filter(ctx, category),
            Some(Click::ClearFilter(category)) => self.clear_filter(ctx, category),
            Some(Click::Badge(code)) => {
                self.badges.select(&code);
                self.refresh_badges(ctx);
            }
            Some(Click::WearBadge) => self.toggle_badge(ctx),
            Some(Click::PetPlace) => self.pet_button(ctx),
            Some(Click::PetHoliday) => self.ask_holiday(ctx),
            Some(Click::BotPlace) => {
                if let Some(id) = self.bots.selected {
                    self.place_bot(ctx, id);
                }
            }
            Some(Click::TitleBar | Click::Pet(_) | Click::PetPreview | Click::Bot(_) | Click::BotPreview) | None => {}
        }
    }

    pub(super) fn sync_filter_inputs(&mut self, ctx: &Ctx) {
        let focus = ctx.state.focus.as_ref().filter(|f| f.owner == NAME);
        let typed = |field: &str| focus.filter(|f| f.field == field).map(|f| f.text.as_str());
        let furni = typed(furni_ui::FILTER_FIELD);
        if let Some(text) = furni.filter(|text| *text != self.furni_text) {
            text.clone_into(&mut self.furni_text);
            self.apply_furni_filter(ctx);
        }
        let pets = typed(pets_ui::FILTER_FIELD);
        if let Some(text) = pets.filter(|text| *text != self.pets.text) {
            text.clone_into(&mut self.pets.text);
            self.refresh_pets(ctx);
        }
        let tokens = typed(collectibles::FILTER_FIELD);
        if let Some(text) = tokens {
            self.type_token_filter(text);
        }
        let count = typed(collectibles::COUNT_FIELD);
        if let Some(text) = count {
            self.type_token_count(text);
        }
        self.sync_room_filter(ctx);
        self.sync_badge_filter(ctx);
        let Some(view) = self.view.as_mut() else { return };
        view.set_filter_text(Category::Collectibles, self.tokens.typed(), tokens.is_some());
        view.set_token_count(self.tokens.count(), count.is_some());
        view.set_filter_text(Category::Furni, &self.furni_text, furni.is_some());
        view.set_filter_text(Category::Pets, &self.pets.text, pets.is_some());
    }
}
