use proto::messages::{CatalogOffer, ClubOffer};
use render::Quad;
use ui::skin::State;
use ui::window::Window;

use super::Writer;
use super::gifts::show_count;
use super::offers::price;
use crate::content::localization::Params;
use crate::modules::game_catalog::price::fill_price;
use crate::modules::game_catalog::product::{furni_of, product_name};
use crate::session::activity_points::flag;
use crate::session::club::{ClubLevel, Subscription};
use crate::windows::dialog::Dialog;

const DISCLAIMER_ENABLED: &str = "disclaimer.credit_spending.enabled";
const DISCLAIMER: &str = "spending_disclaimer";
const SELECT: &str = "select_button";
pub const GIFT_IMAGE: &str = "image";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Confirm,
    Cancel,
    Disclaimer,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|name| match name.as_str() {
        SELECT => Some(Answer::Confirm),
        "cancel_button" | "header_button_close" => Some(Answer::Cancel),
        DISCLAIMER => Some(Answer::Disclaimer),
        _ => None,
    })
}

pub struct BuyDialog {
    pub dialog: Dialog,
    pub page_id: i32,
    pub offer_id: i32,
}

fn subscription_name(writer: &Writer, offer: &ClubOffer, purse: &Subscription) -> String {
    let kind = if purse.level() == ClubLevel::Vip { "extension" } else { "subscription" };
    let (unit, amount) = if offer.months == 0 { ("days", offer.extra_days) } else { ("months", offer.months) };
    writer.text(&format!("catalog.vip.buy.confirm.{kind}.{unit}")).fill_param(&format!("num_{unit}"), &amount.to_string())
}

impl BuyDialog {
    pub fn new(writer: &mut Writer, page_id: i32, offer: &ClubOffer, purse: &Subscription) -> Self {
        let mut root = writer.ui.catalog.club.confirmation.root.clone();
        let disclaimer = flag(&writer.gamedata.variables, DISCLAIMER_ENABLED);
        if !disclaimer {
            root.take("disclaimer");
        }
        let mut window = Window::new(root);
        window.enable(SELECT, !disclaimer);
        window.caption("subscription_name", subscription_name(writer, offer, purse));
        let end = [("day", offer.day), ("month", offer.month), ("year", offer.year)]
            .into_iter()
            .fold(writer.text("catalog.vip.buy.confirm.end_date"), |text, (name, value)| text.fill_param(name, &value.to_string()));
        window.caption("end_date", end);
        if let Some(holder) = window.node_mut("purchase_cost_box") {
            holder.children = vec![fill_price(&writer.ui.catalog.price.root, &price(offer), &writer.icons())];
        }
        crate::windows::autosize(&mut window, writer.ui, writer.cache);
        Self { dialog: Dialog::new(window), page_id, offer_id: offer.id }
    }

    pub fn toggle_disclaimer(&mut self) {
        let window = &mut self.dialog.window;
        let accepted = window.root.find(DISCLAIMER).is_some_and(|n| n.state != State::Selected);
        window.select(DISCLAIMER, accepted);
        window.enable(SELECT, accepted);
    }

    pub fn accepted(&self) -> bool {
        self.dialog.window.root.find(SELECT).is_some_and(|n| n.state != State::Disabled)
    }
}

pub struct SelectDialog {
    pub dialog: Dialog,
    pub offer: CatalogOffer,
    pub image: Vec<Quad>,
}

impl SelectDialog {
    pub fn new(writer: &mut Writer, offer: CatalogOffer) -> Self {
        let mut window = Window::new(writer.ui.catalog.club.gift_confirmation.root.clone());
        window.caption("item_name", product_name(furni_of(writer.gamedata, &offer), &offer));
        show_count(&mut window.root, &offer);
        crate::windows::autosize(&mut window, writer.ui, writer.cache);
        Self { dialog: Dialog::new(window), offer, image: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_to_answers() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "select_button"])), Some(Answer::Confirm));
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Answer::Cancel));
        assert_eq!(classify(&path(&["frame", "disclaimer", "spending_disclaimer"])), Some(Answer::Disclaimer));
        assert_eq!(classify(&path(&["frame"])), None);
    }
}
