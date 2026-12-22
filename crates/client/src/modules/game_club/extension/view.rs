use crate::content::localization::Params;
use assets::gamedata::Gamedata;
use proto::messages::ClubExtendOffer;
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::session::activity_points::icon_style;
use crate::windows::dialog::Dialog;

const TEXTS: &str = "catalog.club.extend.";
const BASIC: &str = "basic.";
const BASIC_ICON: i32 = 17;
const BASIC_ICON_SHIFT: i32 = 15;
const DAYS_PER_MONTH: i32 = 31;
const COIN: &str = "icon_credit_";
const STILL_COINS: [&str; 2] = ["normal_price_icon_left", "you_save_icon_left"];
const SPINNING_COIN: &str = "your_price_icon_left";
const POINT_ICONS: [&str; 3] = ["normal_price_icon_right", "you_save_icon_right", "your_price_icon_right"];
const TEASER: &str = "club_teaser";
const TEASER_SIZE: (i32, i32) = (133, 144);
const TEASER_LEFT: i32 = 1;
const TEASER_IMAGE: &str = "catalogue/vip_extend_tsr.png";
const LATER_LINK: &str = "maybe_later_link";
const LATER_REGION: &str = "maybe_later_region";
const LINK_COLOR: u32 = 0;
const LINK_HOVER_COLOR: u32 = 0x91C2FF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Buy,
    Later,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "buy_now_button" => Some(Click::Buy),
        "header_button_close" | LATER_REGION => Some(Click::Later),
        _ => None,
    })
}

fn image(node: &mut Node, asset: String) {
    for (key, value) in [("asset_uri", asset.as_str()), ("pivot_point", "top left"), ("stretched_x", "false"), ("stretched_y", "false")] {
        node.vars.insert(key.into(), value.into());
    }
}

fn color(node: &mut Node, color: u32) {
    node.vars.insert("text_color".into(), format!("{color:#x}").into());
}

fn expiration(text: impl Fn(&str) -> String, offer: &ClubExtendOffer) -> String {
    if offer.subscription_days_left <= 1 {
        return text("expires_today");
    }
    text("expiration_days_left")
        .fill_param("day", &offer.subscription_days_left.to_string())
        .fill_param("duration", &(DAYS_PER_MONTH * offer.offer.months).to_string())
}

pub struct ExtensionView {
    pub dialog: Dialog,
    pub offer: ClubExtendOffer,
}

impl ExtensionView {
    pub fn new(ui: &UiContent, cache: &mut TextCache, gamedata: &Gamedata, offer: ClubExtendOffer) -> Self {
        let mut window = Window::new(ui.club.extension.root.clone());
        let mut prefix = TEXTS.to_string();
        if !offer.offer.vip {
            prefix.push_str(BASIC);
            if let Some(icon) = window.node_mut("club_level_icon") {
                icon.style = BASIC_ICON;
                icon.rect.x += BASIC_ICON_SHIFT;
            }
        }
        let text = |key: &str| gamedata.texts.get(&format!("{prefix}{key}")).unwrap_or_default();
        for (name, amount) in [
            ("normal_price_price_left", offer.original_credits()),
            ("normal_price_price_right", offer.original_points()),
            ("you_save_price_left", offer.saved_credits()),
            ("you_save_price_right", offer.saved_points()),
            ("your_price_price_left", offer.offer.credits),
            ("your_price_price_right", offer.offer.points),
        ] {
            window.caption(name, amount.to_string());
        }
        window.root.set_caption(&text("confirm.caption"));
        if let Some(title) = window.root.find_tag_mut("_TITLE") {
            title.caption = text("confirm.caption");
        }
        for (name, key) in [
            ("extend_title", "confirm.title"),
            ("normal_price_label", "normal.label"),
            ("you_save_label", "save.label"),
            ("your_price_label", "price.label"),
            (LATER_LINK, "later.link"),
        ] {
            window.caption(name, text(key));
        }
        if let Some(button) = window.node_mut("buy_now_button") {
            button.set_caption(&text("buy.button"));
        }
        window.caption("offer_expiration", expiration(text, &offer));
        let style = icon_style(offer.monthly_points_type, true, &gamedata.variables);
        for name in POINT_ICONS {
            if let Some(icon) = window.node_mut(name) {
                icon.style = style;
            }
        }
        let height = window.root.rect.h;
        if let Some(teaser) = window.node_mut(TEASER) {
            let (w, h) = TEASER_SIZE;
            teaser.rect = ui::skin::Rect::new(TEASER_LEFT, height - h, w, h);
            image(teaser, format!("{}{TEASER_IMAGE}", gamedata.variables.get("image.library.catalogue.url").unwrap_or_default()));
        }
        crate::windows::autosize(&mut window, ui, cache);
        let line = window.root.find("itemlist_vertical").zip(window.root.find("total_amount_line"));
        if let Some(bottom) = line.map(|(list, line)| list.rect.y + line.rect.h + line.rect.y)
            && let Some(background) = window.node_mut("background_container")
        {
            background.rect.h = bottom;
        }
        let mut view = Self { dialog: Dialog::new(window), offer };
        for name in STILL_COINS {
            view.show_coin(name, 0);
        }
        view.spin(0);
        view
    }

    fn show_coin(&mut self, name: &str, frame: usize) {
        if let Some(coin) = self.dialog.window.node_mut(name) {
            image(coin, format!("{COIN}{frame}"));
        }
    }

    pub fn spin(&mut self, frame: usize) {
        self.show_coin(SPINNING_COIN, frame);
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.dialog.hover(x, y);
        let over = self.dialog.window.rect_of(LATER_REGION).is_some_and(|r| r.contains(x, y));
        if let Some(link) = self.dialog.window.node_mut(LATER_LINK) {
            color(link, if over { LINK_HOVER_COLOR } else { LINK_COLOR });
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::ClubOffer;

    use super::*;

    fn offer(days_left: i32) -> ClubExtendOffer {
        let offer = ClubOffer {
            id: 1,
            product_code: "TEST_CLUB".into(),
            credits: 20,
            points: 0,
            points_type: 0,
            vip: true,
            months: 2,
            extra_days: 0,
            giftable: false,
            days_left_after_purchase: 0,
            year: 2031,
            month: 1,
            day: 1,
        };
        ClubExtendOffer { offer, monthly_credits: 25, monthly_points: 0, monthly_points_type: 0, subscription_days_left: days_left }
    }

    #[test]
    fn the_last_day_has_its_own_text() {
        let text = |key: &str| format!("{key} %day% %duration%");
        assert_eq!(expiration(text, &offer(1)), "expires_today %day% %duration%");
        assert_eq!(expiration(text, &offer(3)), "expiration_days_left 3 62");
    }

    #[test]
    fn closing_and_later_dismiss_the_offer() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Click::Later));
        assert_eq!(classify(&path(&["frame", "maybe_later_region", "maybe_later_link"])), Some(Click::Later));
        assert_eq!(classify(&path(&["frame", "buy_now_button"])), Some(Click::Buy));
        assert_eq!(classify(&path(&["frame"])), None);
    }
}
