use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::rules::{self, Recipient};
use crate::content::localization::fill;

pub const IMAGE_SLOT: &str = "sell_furni_image";
pub const PRICE_INPUT: &str = "price_input";
pub const AMOUNT_INPUT: &str = "amount_input";
pub const SEARCH_INPUT: &str = "recipient_search";
pub const RECIPIENT_MENU: &str = "offer_recipient";
const STATS: [&str; 3] = ["average_price", "lowest_price", "suggested_price"];
const DIGITS: &str = "0-9";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    MakeOffer,
    Cancel,
    CopySuggested,
    BuyTokens,
    Menu,
    Field(&'static str),
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "make_offer_button" => Some(Click::MakeOffer),
        "cancel_make_offer_button" | "cancel_buy_tokens_button" | "header_button_close" => Some(Click::Cancel),
        "copy_suggested_price_button" => Some(Click::CopySuggested),
        "buy_tokens_button" => Some(Click::BuyTokens),
        RECIPIENT_MENU => Some(Click::Menu),
        PRICE_INPUT => Some(Click::Field(PRICE_INPUT)),
        AMOUNT_INPUT => Some(Click::Field(AMOUNT_INPUT)),
        SEARCH_INPUT => Some(Click::Field(SEARCH_INPUT)),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Credits,
    Emeralds,
}

impl Currency {
    fn invalid_price(self) -> &'static str {
        match self {
            Self::Credits => "shop.marketplace.invalid.price",
            Self::Emeralds => "shop.marketplace.invalid.price.emeralds",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Credits => "catalog.marketplace.offer.credits",
            Self::Emeralds => "inventory.marketplace.currency.emeralds",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub min: i32,
    pub max: i32,
    pub fee: i32,
    pub half_tax: i32,
    pub expiration_minutes: i32,
    pub currency: Currency,
}

pub struct OfferDialog {
    pub window: Window,
    pub max_amount: i32,
    pub suggested: i32,
    pub furni_name: String,
    friends: Vec<Recipient>,
    recipients: Vec<Option<Recipient>>,
    pub placed: bool,
}

fn caption(window: &Window, name: &str) -> String {
    window.root.find(name).map(|n| n.caption.clone()).unwrap_or_default()
}

pub fn tokens_window(template: &Node, texts: &Variables, price: i32, size: i32) -> Window {
    let mut root = template.clone();
    let info = texts.get("inventory.marketplace.buy_tokens.info").unwrap_or_default();
    let info = fill(&fill(&fill(&info, "price", &price.to_string()), "count", &size.to_string()), "free", &(size - 1).to_string());
    let buy = fill(&texts.get("inventory.marketplace.buy_tokens.buy").unwrap_or_default(), "price", &price.to_string());
    fn walk(node: &mut Node, info: &str, buy: &str) {
        if &*node.kind == "text" && node.caption.contains("%price%") {
            node.caption = info.to_string();
        }
        if &*node.name == "buy_tokens_button" {
            node.set_caption(buy);
        }
        for child in &mut node.children {
            walk(child, info, buy);
        }
    }
    walk(&mut root, &info, &buy);
    let mut window = Window::new(root);
    window.arrange();
    window
}

impl OfferDialog {
    pub fn new(template: &Node, texts: &Variables, name: &str, max_amount: i32, mut friends: Vec<Recipient>, limits: &Limits) -> Self {
        let mut root = template.clone();
        for (input, text) in [(PRICE_INPUT, ""), (AMOUNT_INPUT, "1")] {
            if let Some(n) = root.find_mut(input) {
                n.vars.insert("restrict".into(), DIGITS.into());
                n.caption = text.to_string();
            }
        }
        if let Some(n) = root.find_mut("amount_request") {
            n.caption = fill(&texts.get("sellinmarketplace.amount").unwrap_or_default(), "max_amount", &max_amount.to_string());
        }
        if let Some(n) = root.find_mut("furni_name") {
            n.caption = name.to_string();
        }
        if let Some(n) = root.find_mut("furni_image") {
            n.name = IMAGE_SLOT.into();
        }
        for name in STATS.iter().chain(&["copy_suggested_price_button", "unique_item_overlay_widget", "rarity_item_overlay_widget"]) {
            if let Some(n) = root.find_mut(name) {
                n.visible = false;
            }
        }
        friends.sort_by_key(|f| f.name.to_lowercase());
        let mut dialog = Self {
            window: Window::new(root),
            max_amount,
            suggested: 0,
            furni_name: name.to_string(),
            friends,
            recipients: Vec::new(),
            placed: false,
        };
        dialog.update_recipients(texts, true);
        dialog.set_expiration(texts, limits);
        dialog.check_price(texts, limits);
        dialog.window.arrange();
        dialog
    }

    fn set_expiration(&mut self, texts: &Variables, limits: &Limits) {
        let text = fill(
            &texts.get("inventory.marketplace.make_offer.expiration_info_days").unwrap_or_default(),
            "days",
            &rules::days(limits.expiration_minutes),
        );
        self.window.caption("expiration_info", text);
    }

    pub fn update_recipients(&mut self, texts: &Variables, fresh: bool) {
        let previous = self.selected_recipient();
        let search = caption(&self.window, SEARCH_INPUT);
        self.recipients = rules::recipients(&self.friends, &search);
        let public = row_text(texts, "shop.marketplace.public.offer", "Public offer");
        let title = if self.recipients.is_empty() {
            row_text(texts, "friendlist.search.nofriendsfound", "No friends found")
        } else {
            row_text(texts, "sellinmarketplace.select_friend", "Select a friend")
        };
        let items: Vec<String> = self.recipients.iter().map(|r| r.as_ref().map_or_else(|| public.clone(), |r| r.name.clone())).collect();
        let selection = if fresh { Some(0) } else { self.recipients.iter().position(|r| Some(r) == previous.as_ref()) };
        if let Some(menu) = self.window.node_mut(RECIPIENT_MENU) {
            menu.caption = title;
            ui::dropmenu::populate(menu, items);
            if let Some(index) = selection {
                ui::dropmenu::select(menu, index);
            }
        }
    }

    fn selection(&self) -> Option<usize> {
        self.window.root.find(RECIPIENT_MENU).and_then(ui::dropmenu::selection)
    }

    fn selected_recipient(&self) -> Option<Option<Recipient>> {
        self.selection().and_then(|i| self.recipients.get(i)).cloned()
    }

    pub fn recipient(&self) -> Option<Option<Recipient>> {
        if self.window.root.find(RECIPIENT_MENU).is_none() {
            return Some(None);
        }
        self.selected_recipient()
    }

    pub fn recipient_selected(&mut self, texts: &Variables, limits: &Limits, index: usize) {
        if let Some(menu) = self.window.node_mut(RECIPIENT_MENU) {
            ui::dropmenu::select(menu, index);
        }
        match self.recipients.get(index) {
            Some(None) => self.set_expiration(texts, limits),
            Some(Some(r)) => self.window.caption("expiration_info", offered_to(texts, &r.name)),
            None => {}
        }
        self.check_price(texts, limits);
    }

    pub fn price(&self) -> i32 {
        caption(&self.window, PRICE_INPUT).trim().parse().unwrap_or(0)
    }

    pub fn amount(&mut self) -> i32 {
        let amount = rules::clamp_amount(&caption(&self.window, AMOUNT_INPUT), self.max_amount);
        self.window.caption(AMOUNT_INPUT, amount.to_string());
        amount
    }

    pub fn check_price(&mut self, texts: &Variables, limits: &Limits) {
        let mut price = self.price();
        if price > limits.max {
            self.window.caption(PRICE_INPUT, limits.max.to_string());
            price = limits.max;
        }
        self.amount();
        let revenue = rules::final_price(price, limits.fee, limits.half_tax);
        let choosable = self.window.root.find(RECIPIENT_MENU).is_none() || self.selection().is_some();
        let (text, enabled) = if price < limits.min {
            let raw = texts.get(limits.currency.invalid_price()).unwrap_or_default();
            (fill(&fill(&raw, "minPrice", &limits.min.to_string()), "maxPrice", &limits.max.to_string()), false)
        } else {
            (format!("{}: {revenue}", texts.get("sell.in.marketplace.revenue.label").unwrap_or_default()), choosable)
        };
        self.window.caption("final_price", text);
        if let Some(n) = self.window.node_mut("make_offer_button") {
            n.state = if enabled { State::Default } else { State::Disabled };
        }
    }

    pub fn can_offer(&self) -> bool {
        self.window.root.find("make_offer_button").is_some_and(|n| n.state != State::Disabled)
    }

    pub fn update_stats(&mut self, texts: &Variables, average: i32, period: i32, lowest: i32, suggested: i32) {
        self.suggested = suggested;
        let lines = [
            ("average_price", "inventory.marketplace.make_offer.average_price", average, Some(period)),
            ("lowest_price", "inventory.marketplace.make_offer.lowest_price", lowest, None),
            ("suggested_price", "inventory.marketplace.make_offer.suggested_price", suggested, None),
        ];
        for (name, key, price, days) in lines {
            let Some(n) = self.window.node_mut(name) else { continue };
            if price <= 0 {
                n.visible = false;
                n.caption.clear();
                continue;
            }
            let mut text = texts.get(key).unwrap_or_else(|| key.to_string());
            if let Some(days) = days.filter(|d| *d >= 0) {
                text = fill(&text, "days", &days.to_string());
            }
            n.caption = fill(&text, "price", &price.to_string());
            n.visible = true;
        }
        self.window.show("copy_suggested_price_button", suggested > 0);
        self.window.arrange();
    }
}

pub fn offered_to(texts: &Variables, name: &str) -> String {
    format!("{} {name}", row_text(texts, "shop.marketplace.offered_to.label", "Offered to:"))
}

fn row_text(texts: &Variables, key: &str, fallback: &str) -> String {
    texts.get(key).unwrap_or_else(|| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_fields_map_to_clicks() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "buttons", "make_offer_button"])), Some(Click::MakeOffer));
        assert_eq!(classify(&path(&["frame", "input_border", "price_input"])), Some(Click::Field(PRICE_INPUT)));
        assert_eq!(classify(&path(&["frame", "offer_recipient", "_DROPLIST_REGION"])), Some(Click::Menu));
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Click::Cancel));
    }
}
