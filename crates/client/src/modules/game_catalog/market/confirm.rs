use ui::skin::State;
use ui::window::Window;

use super::offer::MarketOffer;
use super::{Env, row};

pub const IMAGE_SLOT: &str = "market_confirm_image";
const DISCLAIMER: &str = "disclaimer";
const DISCLAIMER_ENABLED: &str = "disclaimer.credit_spending.enabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Buy,
    PriceChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Public,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Buy,
    Cancel,
    Disclaimer,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "buy_button" => Some(Answer::Buy),
        "cancel_button" | "header_button_close" => Some(Answer::Cancel),
        "spending_disclaimer" => Some(Answer::Disclaimer),
        _ => None,
    })
}

pub struct MarketConfirm {
    pub window: Window,
    pub offer: MarketOffer,
    pub purpose: Purpose,
}

impl MarketConfirm {
    pub fn new(env: &Env, kind: ConfirmKind, offer: MarketOffer, purpose: Purpose, average_period: i32, screen: (i32, i32)) -> Self {
        let texts = &env.gamedata.texts;
        let mut root = env.ui.catalog.market.confirmation.root.clone();
        let header = match kind {
            ConfirmKind::Buy => "catalog.marketplace.confirm_header",
            ConfirmKind::PriceChanged => "catalog.marketplace.confirm_higher_header",
        };
        row::set(&mut root, "header_text", texts.get(header).unwrap_or_default());
        row::set(&mut root, "item_name", offer.name(env.gamedata));
        let (price_key, price_fallback) = if offer.is_nft() {
            ("catalog.marketplace.confirm_price.emeralds", "Price: %price% Emeralds")
        } else {
            ("catalog.marketplace.confirm_price", "Price: %price% Credits")
        };
        row::set(&mut root, "item_price", row::text_with(texts, price_key, price_fallback, "price", &offer.price.to_string()));
        let average_key = if offer.is_nft() {
            "catalog.marketplace.offer_details.average_price.emeralds"
        } else {
            "catalog.marketplace.offer_details.average_price"
        };
        match texts.raw(average_key) {
            Some(raw) => {
                let average = if offer.average_price == 0 { " - ".to_string() } else { offer.average_price.to_string() };
                row::set(&mut root, "item_average_price", raw.replace("%days%", &average_period.to_string()).replace("%average%", &average));
            }
            None => row::show(&mut root, "item_average_price", false),
        }
        match texts.raw("catalog.marketplace.offer_details.offer_count") {
            Some(raw) => row::set(&mut root, "offer_count", raw.replace("%count%", &offer.offer_count.to_string())),
            None => row::show(&mut root, "offer_count", false),
        }
        row::show(&mut root, "unique_item_background_bitmap", offer.is_unique());
        for name in ["unique_item_overlay_widget", "rarity_item_overlay_widget"] {
            row::show(&mut root, name, false);
        }
        row::image_slot(&mut root, IMAGE_SLOT);
        let disclaimer = env.gamedata.variables.get(DISCLAIMER_ENABLED).is_some_and(|v| v == "true" || v == "1");
        if !disclaimer && let Some(removed) = root.take(DISCLAIMER) {
            let (w, h) = (root.rect.w, root.rect.h - removed.rect.h);
            root.resize(w, h);
        }
        let mut window = Window::new(root);
        window.enable("buy_button", !disclaimer);
        window.arrange();
        let rect = window.root.rect;
        window.origin = ((screen.0 - rect.w) / 2 - rect.x, (screen.1 - rect.h) / 2 - rect.y);
        Self { window, offer, purpose }
    }

    pub fn toggle_disclaimer(&mut self) {
        let checked = self.window.root.find("spending_disclaimer").is_some_and(|n| n.state == State::Selected);
        self.window.select("spending_disclaimer", !checked);
        self.window.enable("buy_button", !checked);
    }

    pub fn can_buy(&self) -> bool {
        self.window.root.find("buy_button").is_some_and(|n| n.state != State::Disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_disclaimer_map_to_answers() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "buy_button"])), Some(Answer::Buy));
        assert_eq!(classify(&path(&["frame", "disclaimer", "spending_disclaimer"])), Some(Answer::Disclaimer));
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Answer::Cancel));
    }
}
