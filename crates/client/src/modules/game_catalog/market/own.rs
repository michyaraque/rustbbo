use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::offer::MarketOffer;
use super::{EXPIRED, Env, OPEN, SOLD, row};
use crate::content::localization::fill;
use crate::search::fuzzy::{Query, keep_best};

pub const LIST: &str = "item_list";
pub const ROW_PREFIX: &str = "market_own_";
pub const IMAGE_PREFIX: &str = "market_own_image_";
pub const CATEGORY_MENU: &str = "offer_category_dropmenu";
pub const SEARCH_INPUT: &str = "search_input";
const TEMPLATES: [(i32, &str); 3] = [(OPEN, "ongoing_item"), (SOLD, "sold_item"), (EXPIRED, "expired_item")];
const CATEGORIES: [(&str, &str); 3] = [
    ("shop.marketplace.own.offers.category.open", "OPEN"),
    ("shop.marketplace.own.offers.category.sold", "SOLD"),
    ("shop.marketplace.own.offers.category.expired", "EXPIRED"),
];
const ITEMLIST: &str = "_ITEMLIST";

pub enum Action {
    None,
    Cancel(i32),
    RecallAll,
    MarkAsSeen(i32),
    Menu(&'static str),
    Field,
}

pub struct OwnWidget {
    templates: Vec<(i32, Node)>,
    shown: Vec<i32>,
    search: String,
    pub filter: i32,
    loaded: bool,
}

fn list_mut(window: &mut Window) -> Option<&mut Node> {
    let list = window.node_mut(LIST)?;
    if list.find_tag(ITEMLIST).is_some() { list.find_tag_mut(ITEMLIST) } else { Some(list) }
}

fn row_id(path: &[String]) -> Option<i32> {
    path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX)?.parse().ok())
}

fn category_index(category: i32) -> usize {
    match category {
        SOLD => 1,
        EXPIRED => 2,
        _ => 0,
    }
}

fn category_at(index: usize) -> i32 {
    match index {
        1 => SOLD,
        2 => EXPIRED,
        _ => OPEN,
    }
}

pub fn locale_time(ms: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned_datetime(zone.clone()).strftime("%-m/%-d/%Y, %-I:%M:%S %p").to_string())
        .unwrap_or_default()
}

fn status_text(texts: &Variables, offer: &MarketOffer, key: &str, key_at: &str) -> String {
    let plain = texts.get(key).unwrap_or_default();
    match offer.status_time.filter(|&t| t > 0) {
        Some(time) => match texts.get(key_at) {
            Some(raw) => fill(&raw, "timestamp", &locale_time(time, &jiff::tz::TimeZone::system())),
            None => plain,
        },
        None => plain,
    }
}

impl OwnWidget {
    pub fn open(window: &mut Window, texts: &Variables) -> Option<Self> {
        let list = list_mut(window)?;
        let templates = TEMPLATES
            .iter()
            .filter_map(|&(status, name)| {
                let at = list.children.iter().position(|c| &*c.name == name)?;
                Some((status, list.children.remove(at)))
            })
            .collect();
        let mut widget = Self { templates, shown: Vec::new(), search: String::new(), filter: OPEN, loaded: false };
        window.caption(SEARCH_INPUT, "");
        Self::update_search_ui(window);
        let items = CATEGORIES.iter().map(|(key, fallback)| texts.get(key).unwrap_or_else(|| fallback.to_string())).collect();
        crate::windows::dropdown::populate(window, CATEGORY_MENU, items, category_index(OPEN) as i32);
        widget.select_category(window, texts, OPEN);
        Some(widget)
    }

    pub fn update_search_ui(window: &mut Window) {
        let typed = window.root.find(SEARCH_INPUT).is_some_and(|n| !n.caption.is_empty());
        window.show("search_placeholder", !typed);
        window.show("cancel_search_btn", typed);
    }

    pub fn select_category(&mut self, window: &mut Window, texts: &Variables, category: i32) {
        self.filter = category;
        if let Some(menu) = window.node_mut(CATEGORY_MENU)
            && ui::dropmenu::selection(menu) != Some(category_index(category))
        {
            ui::dropmenu::select(menu, category_index(category));
        }
        self.clear(window);
        self.loaded = false;
        window.caption("status_text", texts.get("catalog.marketplace.searching").unwrap_or_default());
        self.bottom_buttons(window, false);
        window.arrange();
    }

    pub fn menu_selected(&mut self, window: &mut Window, texts: &Variables, index: usize) -> Option<i32> {
        let category = category_at(index);
        (category != self.filter).then(|| {
            self.select_category(window, texts, category);
            category
        })
    }

    fn clear(&mut self, window: &mut Window) {
        self.shown.clear();
        if let Some(list) = list_mut(window) {
            list.children.clear();
            list.scroll = 0;
        }
    }

    fn bottom_buttons(&self, window: &mut Window, enabled: bool) {
        let open = self.filter == OPEN;
        window.show("recall_all_button", open);
        window.enable("recall_all_button", enabled && open);
        window.show("mark_as_seen_button", !open);
        window.enable("mark_as_seen_button", enabled && !open);
    }

    pub fn list_updated(&mut self, window: &mut Window, env: &Env, own: Option<&[MarketOffer]>) {
        let Some(own) = own else { return };
        self.loaded = true;
        self.apply_search(window, env, own);
    }

    pub fn apply_search(&mut self, window: &mut Window, env: &Env, own: &[MarketOffer]) {
        if !self.loaded {
            return;
        }
        let mut query = Query::new(&self.search);
        let mut found: Vec<_> = own.iter().filter_map(|offer| Some((offer.find(&mut query, env.gamedata)?, offer))).collect();
        keep_best(&mut found);
        let filtered: Vec<&MarketOffer> = found.into_iter().map(|(_, offer)| offer).collect();
        self.clear(window);
        let texts = &env.gamedata.texts;
        let rows: Vec<Node> = filtered.iter().filter_map(|o| self.row(env, texts, o)).collect();
        self.shown = filtered.iter().filter(|o| self.template(o.status).is_some()).map(|o| o.offer_id).collect();
        if let Some(list) = list_mut(window) {
            list.children = rows;
        }
        self.summary(window, texts, own.len());
    }

    fn template(&self, status: i32) -> Option<&Node> {
        self.templates.iter().find(|(s, _)| *s == status).map(|(_, n)| n)
    }

    fn row(&self, env: &Env, texts: &Variables, offer: &MarketOffer) -> Option<Node> {
        let mut row = self.template(offer.status)?.clone();
        row.name = format!("{ROW_PREFIX}{}", offer.offer_id).into();
        row::set(&mut row, "item_name", offer.name(env.gamedata));
        row::set(&mut row, "item_desc", offer.description(env.gamedata));
        let price = if offer.is_nft() {
            format!("{} {}", offer.price, row::text_or(texts, "inventory.marketplace.currency.emeralds", "Emeralds"))
        } else {
            texts.get("catalog.marketplace.offer.price_own_item").unwrap_or_default()
        };
        row::set(&mut row, "item_price", price.replace("%price%", &offer.price.to_string()));
        match offer.status {
            OPEN => row::set(&mut row, "item_time", row::time_left(texts, offer.time_left_minutes)),
            SOLD => row::set(&mut row, "item_sold", status_text(texts, offer, "catalog.marketplace.offer.sold", "catalog.marketplace.offer.sold_at")),
            _ => row::set(
                &mut row,
                "item_expired",
                status_text(texts, offer, "catalog.marketplace.offer.expired", "catalog.marketplace.offer.expired_at"),
            ),
        }
        row::image_slot(&mut row, &format!("{IMAGE_PREFIX}{}", offer.offer_id));
        row::overlays(&mut row, offer);
        for name in ["unique_item_overlay_widget", "rarity_item_overlay_widget"] {
            row::show(&mut row, name, false);
        }
        Some(row)
    }

    fn summary(&self, window: &mut Window, texts: &Variables, all: usize) {
        let status = if self.shown.is_empty() {
            texts.get("catalog.marketplace.no_items").unwrap_or_default()
        } else {
            texts.get("catalog.marketplace.items_found").unwrap_or_default().replace("%count%", &self.shown.len().to_string())
        };
        window.caption("status_text", status);
        self.bottom_buttons(window, all > 0);
        window.arrange();
    }

    pub fn remove_ids(&mut self, window: &mut Window, env: &Env, ids: &[i32], all: usize) {
        if let Some(list) = list_mut(window) {
            list.children.retain(|c| !c.name.strip_prefix(ROW_PREFIX).and_then(|i| i.parse().ok()).is_some_and(|i: i32| ids.contains(&i)));
        }
        self.shown.retain(|id| !ids.contains(id));
        if self.loaded {
            self.summary(window, &env.gamedata.texts, all);
        }
    }

    pub fn perform_search(&mut self, window: &mut Window, env: &Env, own: &[MarketOffer]) {
        self.search = window.root.find(SEARCH_INPUT).map(|n| n.caption.clone()).unwrap_or_default();
        self.apply_search(window, env, own);
    }

    pub fn clear_search(&mut self, window: &mut Window, env: &Env, own: &[MarketOffer]) {
        window.caption(SEARCH_INPUT, "");
        self.search.clear();
        Self::update_search_ui(window);
        self.apply_search(window, env, own);
    }

    pub fn click(&self, window: &Window, path: &[String]) -> Action {
        let enabled = |name: &str| window.root.find(name).is_some_and(|n| n.visible && n.state != State::Disabled);
        let has = |name: &str| path.iter().any(|p| p == name);
        if let Some(id) = row_id(path) {
            return if has("pick_button") { Action::Cancel(id) } else { Action::None };
        }
        if has("recall_all_button") && enabled("recall_all_button") {
            return Action::RecallAll;
        }
        if has("mark_as_seen_button") && enabled("mark_as_seen_button") {
            return Action::MarkAsSeen(self.filter);
        }
        if has(CATEGORY_MENU) {
            return Action::Menu(CATEGORY_MENU);
        }
        if has(SEARCH_INPUT) {
            return Action::Field;
        }
        Action::None
    }

    pub fn wants_search(path: &[String]) -> bool {
        path.iter().any(|p| p == "search_button")
    }

    pub fn wants_clear(path: &[String]) -> bool {
        path.iter().any(|p| p == "cancel_search_btn")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_offers_show_their_time_like_an_english_browser() {
        let utc = jiff::tz::TimeZone::UTC;
        assert_eq!(locale_time(1_765_036_000_000, &utc), "12/6/2025, 3:46:40 PM");
        assert_eq!(locale_time(1_764_982_800_000, &utc), "12/6/2025, 1:00:00 AM");
    }

    #[test]
    fn categories_map_to_menu_rows() {
        assert_eq!((category_index(SOLD), category_at(2), category_at(7)), (1, EXPIRED, OPEN));
    }
}
