use super::{CatalogView, set_var};
use crate::content::localization::Params;
use crate::modules::game_catalog::price::Price;

pub const QUANTITY_INPUT: &str = "text_value";
const SPINNER: &str = "spinnerWidget";
const TOTAL: &str = "totalPriceWidget";
const CREDITS: i32 = -1;
const CLEARED: [&str; 5] = ["plus", "amount_text_left", "total_left", "total_right", "currency_indicator_bitmap_left"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundleView {
    pub quantity: i32,
    pub discount: i32,
    pub price: Price,
    pub focused: bool,
}

impl CatalogView {
    pub fn set_bundle(&mut self, bundle: Option<&BundleView>, bonus_text: &str) {
        let Some(page) = self.window.root.find_mut("layoutContainer") else { return };
        let Some(b) = bundle else {
            for name in [SPINNER, TOTAL] {
                if let Some(n) = page.find_mut(name) {
                    n.visible = false;
                }
            }
            return;
        };
        let Some(total) = page.find_mut(TOTAL) else { return };
        total.visible = true;
        for name in CLEARED {
            if let Some(n) = total.find_mut(name) {
                n.visible = false;
            }
        }
        let price = b.price.times(b.quantity);
        let both = price.credits > 0 && price.points > 0;
        let mut set = |name: &str, caption: Option<String>, style: Option<i32>| {
            if let Some(n) = total.find_mut(name) {
                n.visible = true;
                if let Some(c) = caption {
                    n.caption = c;
                }
                if let Some(s) = style {
                    n.style = s;
                }
            }
        };
        if price.credits > 0 {
            let (amount, icon) = if both {
                set("plus", None, None);
                ("amount_text_left", "currency_indicator_bitmap_left")
            } else {
                ("amount_text_right", "currency_indicator_bitmap_right")
            };
            set(amount, Some(price.credits.to_string()), None);
            set(icon, None, Some(self.currency.style(CREDITS, true)));
        }
        if price.points > 0 {
            set("amount_text_right", Some(price.points.to_string()), None);
            set("currency_indicator_bitmap_right", None, Some(self.currency.style(price.points_type, true)));
        }
        let Some(spinner) = page.find_mut(SPINNER) else { return };
        spinner.visible = true;
        if let Some(input) = spinner.find_mut(QUANTITY_INPUT) {
            input.caption = b.quantity.to_string();
            set_var(input, "caret", if b.focused { "true" } else { "false" });
        }
        if let Some(n) = spinner.find_mut("discountContainer") {
            n.visible = b.discount > 0;
        }
        if let Some(n) = spinner.find_mut("promo.info") {
            n.caption = bonus_text.fill_param("amount", &b.discount.to_string());
        }
        self.window.arrange();
    }
}
