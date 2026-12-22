use crate::content::localization::Params;
use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::Window;

use super::offer::Offer;
use crate::session::activity_points::CurrencyIcons;
use crate::modules::game_catalog::price::{Price, fill_price};
use crate::session::wallet::Wallet;

const TIME_LEFT: &str = "txt_time_left";
const TIME_LEFT_TOKEN: &str = "%timeleft%";
const QUANTITY_INPUT: &str = "quantity_input";
const QUANTITY_MAX: i32 = 999;
const DEFAULT_ICON: &str = "targetedoffers/offer_default_icon.png";
const DEFAULT_ILLUSTRATION: &str = "targetedoffers/offer_default.png";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferClick {
    Maximize,
    Minimize,
    GetCredits,
    Buy,
    Cancel,
    Confirm,
    Quantity,
}

pub struct Texts<'a> {
    pub texts: &'a Variables,
    pub image_library: &'a str,
}

impl Texts<'_> {
    pub fn get(&self, key: &str, fallback: &str, offer: &Offer) -> String {
        self.texts.get(key).unwrap_or_else(|| fallback.to_string()).fill_param("itemsleft", &offer.data.purchase_limit.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Minimized,
    Dialog,
    Confirmation,
}

pub struct OfferView {
    pub kind: Kind,
    pub window: Window,
    pub quantity: i32,
    time_template: String,
    timed: bool,
}

fn parse_leading_int(text: &str) -> Option<i32> {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i32>().ok().map(|v| v * sign)
}

fn price(offer: &Offer, quantity: i32) -> Price {
    Price { credits: offer.data.price_in_credits, points: offer.data.price_in_activity_points, points_type: offer.data.activity_point_type }
        .times(quantity)
}

impl OfferView {
    pub fn minimized(template: &Node, offer: &Offer, texts: &Texts) -> Self {
        let mut window = Window::new(template.clone());
        window.caption("txt_title", texts.get(&offer.data.title, &offer.data.title, offer));
        let icon = if offer.data.icon_image_url.is_empty() { DEFAULT_ICON } else { &offer.data.icon_image_url };
        if let Some(n) = window.node_mut("bmp_icon") {
            n.vars.insert("asset_uri".into(), format!("{}{icon}", texts.image_library).into());
        }
        let time_template = texts.get("targeted.offer.minimized.timeleft", "", offer);
        Self { kind: Kind::Minimized, window, quantity: 1, time_template, timed: offer.has_expiration() }
    }

    pub fn dialog(template: &Node, offer: &Offer, quantity: i32, texts: &Texts, preview_override: &str) -> Self {
        let mut root = template.clone();
        let title = texts.get(&offer.data.title, &offer.data.title, offer);
        root.set_caption(&title);
        let mut window = Window::new(root);
        window.caption("txt_title", title);
        window.caption("txt_description", texts.get(&offer.data.description, &offer.data.description, offer));
        window.caption("txt_price_label", texts.get("targeted.offer.price.label", "targeted.offer.price.label", offer));
        let image = if !preview_override.is_empty() {
            preview_override
        } else if !offer.data.image_url.is_empty() {
            &offer.data.image_url
        } else {
            DEFAULT_ILLUSTRATION
        };
        if let Some(n) = window.node_mut("bmp_illustration") {
            n.vars.insert("asset_uri".into(), format!("{}{image}", texts.image_library).into());
        }
        window.caption(QUANTITY_INPUT, quantity.to_string());
        let time_template = texts.get("targeted.offer.timeleft", "", offer);
        Self { kind: Kind::Dialog, window, quantity, time_template, timed: true }
    }

    pub fn confirmation(
        template: &Node,
        price_template: &Node,
        offer: &Offer,
        quantity: i32,
        texts: &Texts,
        icons: &CurrencyIcons,
        disclaimer: bool,
    ) -> Self {
        let mut root = template.clone();
        if !disclaimer {
            root.take("disclaimer");
        }
        let mut window = Window::new(root);
        window.caption("product_name", texts.get(&offer.data.title, &offer.data.title, offer));
        if let Some(holder) = window.node_mut("purchase_cost_box") {
            holder.children = vec![fill_price(price_template, &price(offer, quantity), icons)];
        }
        if quantity > 1 {
            window.caption("quantity", format!("X {quantity}"));
        }
        Self { kind: Kind::Confirmation, window, quantity, time_template: String::new(), timed: false }
    }

    pub fn timed(&self) -> bool {
        self.timed
    }

    pub fn set_time_left(&mut self, formatted: String) {
        match self.kind {
            Kind::Minimized => {
                let text = if self.time_template.is_empty() { formatted } else { self.time_template.replace(TIME_LEFT_TOKEN, &formatted) };
                self.window.caption(TIME_LEFT, text);
            }
            Kind::Dialog => {
                self.window.caption(TIME_LEFT, formatted);
                if self.time_template.is_empty() {
                    return;
                }
                let at = self.time_template.find(TIME_LEFT_TOKEN).unwrap_or(0);
                let mut before = self.time_template[..at].to_string();
                before.pop();
                let after = self.time_template.get(at + TIME_LEFT_TOKEN.len()..).unwrap_or_default().to_string();
                self.window.caption("txt_time_left_label_1", before);
                self.window.caption("txt_time_left_label_2", after);
            }
            Kind::Confirmation => {}
        }
    }

    pub fn update_price(&mut self, offer: &Offer) {
        self.window.caption("txt_price_credits", (self.quantity * offer.data.price_in_credits).to_string());
        self.window.caption("txt_price_activityPoints", (self.quantity * offer.data.price_in_activity_points).to_string());
    }

    pub fn update_buttons(&mut self, offer: &Offer, wallet: &Wallet) {
        let affordable = offer.affordable(wallet, self.quantity);
        if affordable {
            self.window.caption("txt_status", "");
        }
        self.window.show("cnt_quantity", offer.data.purchase_limit > 1);
        self.window.show("btn_get_credits", !affordable);
        self.window.enable("btn_buy", affordable && offer.quantity_valid(self.quantity));
        self.window.arrange();
    }

    pub fn typed_quantity(&mut self, offer: &Offer, text: &str) -> Option<String> {
        match parse_leading_int(text) {
            Some(value) if value != 0 && value <= QUANTITY_MAX && value <= offer.data.purchase_limit => {
                self.quantity = value;
                None
            }
            _ => Some(self.quantity.to_string()),
        }
    }

    pub fn classify(&self, path: &[String]) -> Option<OfferClick> {
        if self.kind == Kind::Minimized {
            return Some(OfferClick::Maximize);
        }
        path.iter().rev().find_map(|n| match (self.kind, n.as_str()) {
            (Kind::Dialog, "header_button_close") => Some(OfferClick::Minimize),
            (Kind::Dialog, "btn_get_credits") => Some(OfferClick::GetCredits),
            (Kind::Dialog, "btn_buy") => Some(OfferClick::Buy),
            (Kind::Dialog, QUANTITY_INPUT) => Some(OfferClick::Quantity),
            (Kind::Confirmation, "header_button_close" | "cancel_button") => Some(OfferClick::Cancel),
            (Kind::Confirmation, "buy_button") => Some(OfferClick::Confirm),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::TargetedOfferData;

    fn offer(limit: i32) -> Offer {
        Offer::new(TargetedOfferData { purchase_limit: limit, price_in_credits: 4, ..TargetedOfferData::default() }, 0.0)
    }

    fn text(name: &str) -> Node {
        Node { name: name.into(), kind: "text".into(), ..Node::default() }
    }

    #[test]
    fn dialog_time_left_splits_the_template_around_the_token() {
        let template =
            Node { children: vec![text(TIME_LEFT), text("txt_time_left_label_1"), text("txt_time_left_label_2")], ..Node::default() };
        let vars = Variables::parse("targeted.offer.timeleft=Ends in %timeleft% hurry");
        let texts = Texts { texts: &vars, image_library: "" };
        let mut view = OfferView::dialog(&template, &offer(2), 1, &texts, "");
        view.set_time_left("01:00".into());
        let caption = |n: &str| view.window.root.find(n).map(|n| n.caption.clone()).unwrap_or_default();
        assert_eq!(caption("txt_time_left_label_1"), "Ends in");
        assert_eq!(caption("txt_time_left_label_2"), " hurry");
        assert_eq!(caption(TIME_LEFT), "01:00");
    }

    #[test]
    fn quantity_input_rejects_values_above_the_limit() {
        let template = Node { children: vec![text(QUANTITY_INPUT)], ..Node::default() };
        let vars = Variables::default();
        let texts = Texts { texts: &vars, image_library: "" };
        let o = offer(3);
        let mut view = OfferView::dialog(&template, &o, 1, &texts, "");
        assert_eq!(view.typed_quantity(&o, "2"), None);
        assert_eq!(view.quantity, 2);
        assert_eq!(view.typed_quantity(&o, "5"), Some("2".into()));
        assert_eq!(view.typed_quantity(&o, "0"), Some("2".into()));
        assert_eq!(view.typed_quantity(&o, "x"), Some("2".into()));
        assert_eq!(view.typed_quantity(&o, "3a"), None);
        assert_eq!(view.quantity, 3);
    }
}
