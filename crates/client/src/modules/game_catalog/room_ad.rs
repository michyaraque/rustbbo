use proto::messages::{AdRoom, CatalogOffer, EventCategory, PurchaseRoomAd, RoomAdPurchaseInfo};
use ui::layout::Node;
use ui::window::Window;

use super::price::{Price, fill_price};
use super::{Catalog, NAME};
use crate::content::localization::Params;
use crate::host::{Ctx, Focus, RoomAdExtension};
use crate::session::activity_points::{CurrencyIcons, flag};
use crate::windows::dropdown::{self, DropPopup};

pub const WIDGET: &str = "roomAdsCatalogWidget";
pub const PAGE: &str = "room_ad";
const NAME_INPUT: &str = "name_input_text";
const DESCRIPTION_INPUT: &str = "desc_input_text";
const CATEGORIES: &str = "categories_list";
const ROOMS: &str = "room_drop_menu";
const MENUS: [&str; 2] = [CATEGORIES, ROOMS];
const TEXT: &str = "ctlg_text_1";
const PRICE: &str = "price_container";
const DURATION: &str = "room_ad.duration.minutes";
const DEFAULT_DURATION: f64 = 120.0;
const LIMITED_EXTENSION: &str = "roomad.limited_extension";
const NO_ROOM: &str = "roomad.no.available.room";
const MAX_ROOM_NAME: usize = 25;
const MIN_NAME: usize = 5;
const VIP_LEVEL: i32 = 2;

#[derive(Debug, Clone, PartialEq)]
struct Purchase {
    name: Option<String>,
    description: String,
    flat_id: i32,
    offer_id: i32,
    extended: bool,
    extended_flat_id: i32,
    room_name: String,
    expires_ms: Option<f64>,
    category_id: i32,
}

impl Default for Purchase {
    fn default() -> Self {
        Self {
            name: None,
            description: String::new(),
            flat_id: 0,
            offer_id: 0,
            extended: false,
            extended_flat_id: -1,
            room_name: String::new(),
            expires_ms: None,
            category_id: -1,
        }
    }
}

impl Purchase {
    fn clear(&mut self) {
        *self = Self { offer_id: self.offer_id, expires_ms: self.expires_ms, ..Self::default() };
    }
}

#[derive(Default)]
pub struct RoomAds {
    categories: Vec<EventCategory>,
    rooms: Option<Vec<AdRoom>>,
    vip: bool,
    purchase: Option<Purchase>,
    name: String,
    description: String,
    popup: Option<DropPopup>,
}

fn shortened(name: &str) -> String {
    if name.chars().count() > MAX_ROOM_NAME { format!("{}...", name.chars().take(MAX_ROOM_NAME).collect::<String>()) } else { name.to_string() }
}

fn active_room(ctx: &Ctx) -> i32 {
    ctx.state.room.as_ref().map_or(0, |r| r.room_id)
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string())
}

impl RoomAds {
    pub fn set_categories(&mut self, categories: Vec<EventCategory>) {
        self.categories = categories;
    }

    fn visible_categories(&self) -> impl Iterator<Item = &EventCategory> {
        self.categories.iter().filter(|c| c.visible)
    }

    fn duration(&self, ctx: &Ctx, extending: bool) -> f64 {
        let variables = ctx.state.boot.as_ref().map(|b| &b.gamedata.variables);
        let base = variables.and_then(|v| v.get(DURATION)).and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_DURATION);
        let expires = self.purchase.as_ref().and_then(|p| p.expires_ms).filter(|_| extending && variables.is_some_and(|v| flag(v, LIMITED_EXTENSION)));
        expires.map_or(base, |at| (ctx.time() * 1000.0 - at) / 60_000.0 + base)
    }

    fn show_duration(&self, ctx: &Ctx, window: &mut Window, extending: bool) {
        window.caption(TEXT, text(ctx, "roomad.catalog_text").fill_param("duration", &self.duration(ctx, extending).to_string()));
    }

    fn show_categories(&self, ctx: &Ctx, window: &mut Window) {
        let names = self.visible_categories().map(|c| text(ctx, &format!("navigator.searchcode.title.eventcategory__{}", c.id))).collect();
        dropdown::populate(window, CATEGORIES, names, 0);
    }

    pub fn open(&mut self, ctx: &mut Ctx, window: &mut Window) {
        self.popup = None;
        self.name.clear();
        self.description.clear();
        self.rooms = None;
        ctx.send("GetRoomAdPurchaseInfo", |_| {});
        ctx.send("RoomAdPurchaseInitiated", |_| {});
        self.show_duration(ctx, window, true);
        self.show_categories(ctx, window);
    }

    pub fn extend(&mut self, ctx: &Ctx, extension: &RoomAdExtension) {
        let flat_id = active_room(ctx);
        self.purchase = Some(Purchase {
            name: Some(extension.name.clone()),
            description: extension.description.clone(),
            flat_id,
            offer_id: 0,
            extended: true,
            extended_flat_id: flat_id,
            room_name: extension.room_name.clone(),
            expires_ms: Some(extension.expires_ms),
            category_id: extension.category_id,
        });
    }

    pub fn received(&mut self, ctx: &Ctx, window: &mut Window, info: RoomAdPurchaseInfo) {
        self.vip = info.vip;
        let mut rooms = info.rooms;
        let extending = self.purchase.as_ref().filter(|p| p.extended).cloned();
        if let Some(p) = &extending {
            self.name = p.name.clone().unwrap_or_default();
            self.description.clone_from(&p.description);
            rooms.push(AdRoom { id: p.flat_id, name: p.room_name.clone(), has_controllers: false });
        }
        self.rooms = Some(rooms);
        self.show_categories(ctx, window);
        self.set_default_room(ctx, window, active_room(ctx), true);
    }

    pub fn set_default_room(&mut self, ctx: &Ctx, window: &mut Window, room_id: i32, populate: bool) {
        let Some(rooms) = self.rooms.as_ref() else { return };
        let index = rooms.iter().rposition(|r| r.id == room_id).unwrap_or(0);
        if populate {
            let names = if rooms.is_empty() { vec![text(ctx, NO_ROOM)] } else { rooms.iter().map(|r| shortened(&r.name)).collect() };
            dropdown::populate(window, ROOMS, names, index as i32);
        } else if let Some(menu) = window.node_mut(ROOMS) {
            ui::dropmenu::select(menu, index);
        }
        if let Some(room) = rooms.get(index) {
            self.purchase.get_or_insert_default().flat_id = room.id;
        }
    }

    pub fn offer(&mut self, offers: &[CatalogOffer]) -> Option<usize> {
        let index = match offers {
            [_] => 0,
            _ => offers.iter().position(|o| (o.club_level == VIP_LEVEL) == self.vip)?,
        };
        self.purchase.get_or_insert_default().offer_id = offers[index].id;
        Some(index)
    }

    pub fn show_price(window: &mut Window, template: &Node, price: &Price, icons: &CurrencyIcons) {
        if let Some(holder) = window.node_mut(PRICE) {
            holder.children = vec![fill_price(template, price, icons)];
        }
    }

    pub fn observe(&mut self, ctx: &Ctx, window: &mut Window) {
        for (field, value) in [(NAME_INPUT, &mut self.name), (DESCRIPTION_INPUT, &mut self.description)] {
            let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, field)).map(|f| f.text.as_str());
            if let Some(typed) = typed.filter(|t| *t != value.as_str()) {
                *value = typed.to_string();
                if let Some(purchase) = self.purchase.as_mut() {
                    match field {
                        NAME_INPUT => purchase.name = Some(value.clone()),
                        _ => purchase.description.clone_from(value),
                    }
                }
            }
            if let Some(input) = window.node_mut(field) {
                input.caption.clone_from(value);
                input.vars.insert("caret".into(), if typed.is_some() { "true" } else { "false" }.into());
            }
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, window: &Window, path: &[String]) -> bool {
        let on = |name: &str| path.iter().any(|p| p == name);
        for (field, value) in [(NAME_INPUT, &self.name), (DESCRIPTION_INPUT, &self.description)] {
            if on(field) {
                ctx.state.focus = Some(Focus::new(NAME, field, value.clone()));
                return true;
            }
        }
        let Some(menu) = MENUS.into_iter().find(|m| on(m)) else { return false };
        if let Some(boot) = ctx.state.boot.clone() {
            self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, window, menu, ctx.state.ui.desktop);
        }
        true
    }

    pub fn click_popup(&mut self, ctx: &Ctx, window: &mut Window, x: i32, y: i32) -> bool {
        let Some(popup) = self.popup.take() else { return false };
        let inside = popup.window.contains(x, y);
        if let Some(index) = popup.picked(x, y) {
            if let Some(menu) = window.node_mut(popup.menu) {
                ui::dropmenu::select(menu, index);
            }
            match popup.menu {
                CATEGORIES => self.pick_category(index),
                _ => self.pick_room(ctx, window, index),
            }
        }
        inside
    }

    fn pick_category(&mut self, index: usize) {
        let id = self.visible_categories().nth(index).map_or(-1, |c| c.id);
        if let Some(purchase) = self.purchase.as_mut() {
            purchase.category_id = id;
        }
    }

    fn pick_room(&mut self, ctx: &Ctx, window: &mut Window, index: usize) {
        let Some(room) = self.rooms.as_ref().and_then(|r| r.get(index)).map(|r| r.id) else { return };
        let Some(purchase) = self.purchase.as_mut() else { return };
        purchase.flat_id = room;
        let extending = room == purchase.extended_flat_id;
        self.show_duration(ctx, window, extending);
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
    }

    pub fn popup_mut(&mut self) -> Option<&mut Window> {
        self.popup.as_mut().map(|p| &mut p.window)
    }

    pub fn missing(&self, offer_id: i32) -> Option<&'static str> {
        let purchase = self.purchase.as_ref().filter(|p| p.offer_id == offer_id)?;
        if purchase.flat_id == 0 {
            return Some("${roomad.alert.no.available.room}");
        }
        let named = purchase.name.as_deref().is_some_and(|n| n.chars().count() >= MIN_NAME && !n.starts_with(' '));
        (!named).then_some("${roomad.alert.name.empty}")
    }

    pub fn order(&mut self, page_id: i32, offer_id: i32, now_ms: f64) -> Option<PurchaseRoomAd> {
        let purchase = self.purchase.as_mut().filter(|p| p.offer_id == offer_id)?;
        purchase.extended &= purchase.expires_ms.is_none_or(|at| at >= now_ms);
        Some(PurchaseRoomAd {
            page_id,
            offer_id,
            flat_id: purchase.flat_id,
            name: purchase.name.clone().unwrap_or_default(),
            extended: purchase.extended,
            description: purchase.description.clone(),
            category_id: purchase.category_id,
        })
    }

    pub fn purchased(&mut self, ctx: &mut Ctx) {
        ctx.send("GetRoomAdPurchaseInfo", |_| {});
        self.name.clear();
        self.description.clear();
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_INPUT) || f.is(NAME, DESCRIPTION_INPUT)) {
            ctx.state.focus = None;
        }
        if let Some(purchase) = self.purchase.as_mut() {
            purchase.clear();
        }
    }
}

impl Catalog {
    pub(super) fn room_ad_info(&mut self, ctx: &mut Ctx, info: RoomAdPurchaseInfo) {
        let (Some(view), Some(page)) = (self.view.as_mut().filter(|v| v.has(WIDGET)), self.page.as_ref()) else { return };
        self.room_ads.received(ctx, &mut view.window, info);
        let index = self.room_ads.offer(&page.offers);
        self.select(ctx, index);
        if let (Some(view), Some(offer)) = (self.view.as_mut(), index.and_then(|i| self.page.as_ref()?.offers.get(i))) {
            view.show_room_ad_price(&Price::of(offer));
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ads(purchase: Purchase) -> RoomAds {
        RoomAds { purchase: Some(purchase), ..RoomAds::default() }
    }

    fn ready() -> Purchase {
        Purchase { name: Some("Party".into()), flat_id: 9, offer_id: 4, ..Purchase::default() }
    }

    #[test]
    fn a_promotion_needs_a_room_and_a_name_of_five_letters() {
        assert_eq!(ads(ready()).missing(4), None);
        assert_eq!(ads(Purchase { flat_id: 0, ..ready() }).missing(4), Some("${roomad.alert.no.available.room}"));
        for name in [None, Some("Fest"), Some(" Party")] {
            assert_eq!(ads(Purchase { name: name.map(String::from), ..ready() }).missing(4), Some("${roomad.alert.name.empty}"));
        }
        assert_eq!(ads(Purchase::default()).missing(4), None);
    }

    #[test]
    fn an_expired_event_is_bought_as_a_new_one() {
        let extended = Purchase { extended: true, expires_ms: Some(1000.0), ..ready() };
        assert!(ads(extended.clone()).order(1, 4, 900.0).unwrap().extended);
        assert!(!ads(extended).order(1, 4, 1100.0).unwrap().extended);
        assert!(ads(ready()).order(1, 5, 0.0).is_none());
    }

    #[test]
    fn long_room_names_are_cut_at_twenty_five_letters() {
        assert_eq!(shortened("Garden"), "Garden");
        assert_eq!(shortened("A very long name for a small room"), "A very long name for a sm...");
    }
}
