use ui::layout::Node;
use ui::window::Window;

use super::price::{Price, fill_price};
use crate::session::activity_points::CurrencyIcons;
use crate::content::CatalogLayouts;

pub const IMAGE_SLOT: &str = "product_image";
const REMOVED: [&str; 1] = ["disclaimer"];
const HIDDEN: [&str; 2] = ["nft_image", "raffle_container"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Buy,
    Cancel,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|p| match p.as_str() {
        "buy_button" => Some(Answer::Buy),
        "cancel_button" | "header_button_close" => Some(Answer::Cancel),
        _ => None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    pub page_id: i32,
    pub offer_id: i32,
    pub extra: String,
    pub quantity: i32,
    pub class: String,
    pub color: u16,
}

pub struct Confirmation {
    pub window: Window,
    pub purchase: Purchase,
    pub pending: bool,
    pub gift: bool,
}

fn remove(node: &mut Node, name: &str) {
    if node.take(name).is_none() {
        log::debug!("purchase confirmation has no {name}");
    }
}

impl Confirmation {
    pub fn new(
        layouts: &CatalogLayouts,
        purchase: Purchase,
        name: &str,
        price: Price,
        bonus: Option<&str>,
        icons: &CurrencyIcons,
        screen: (i32, i32),
    ) -> Self {
        let mut root = layouts.confirmation.root.clone();
        for name in REMOVED {
            remove(&mut root, name);
        }
        if purchase.quantity > 1 {
            if let Some(n) = root.find_mut("quantity") {
                n.caption = format!("X {}", purchase.quantity);
            }
        } else {
            remove(&mut root, "quantity");
        }
        if let Some(n) = root.find_mut("freeQuantity") {
            n.visible = bonus.is_some();
            n.caption = bonus.unwrap_or_default().to_string();
        }
        for name in HIDDEN {
            if let Some(n) = root.find_mut(name) {
                n.visible = false;
            }
        }
        if let Some(n) = root.find_mut("product_name") {
            n.caption = name.to_string();
        }
        if let Some(holder) = root.find_mut("purchase_cost_box") {
            holder.children = vec![fill_price(&layouts.price.root, &price.times(purchase.quantity), icons)];
        }
        let mut window = Window::new(root);
        window.arrange();
        window.center(screen);
        Self { window, purchase, pending: false, gift: false }
    }

    pub fn show_picture(&mut self, asset: &str) {
        if let Some(n) = self.window.node_mut(IMAGE_SLOT) {
            for (key, value) in [("asset_uri", asset), ("pivot_point", "center"), ("stretched_x", "false"), ("stretched_y", "false")] {
                n.vars.insert(key.into(), value.into());
            }
        }
    }

    pub fn turn_into_gifting(&mut self, button: &str, title: &str) {
        self.gift = true;
        if let Some(n) = self.window.node_mut("buy_button") {
            n.set_caption(button);
        }
        self.window.root.set_caption(title);
    }

    pub fn send(&mut self) {
        self.pending = true;
        self.window.enable("buy_button", false);
        self.window.enable("cancel_button", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_to_answers() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "buttons", "buy_button"])), Some(Answer::Buy));
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Answer::Cancel));
        assert_eq!(classify(&path(&["frame", "content"])), None);
    }
}
