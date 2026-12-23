use crate::content::localization::Params;
use assets::gamedata::Gamedata;
use proto::messages::KickbackInfo;
use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Frame, State};
use crate::modules::game_inventory::badges_view::badge_url;
use crate::modules::game_messenger::time::friendly_text;
use crate::session::club::{ClubStatus, Subscription};
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;
use crate::windows::html_texts::HtmlTexts;

const AVATAR: &str = "avatar";
const BADGE: &str = "hc_badge";
const POSTIT: &str = "special_content_postit";
const SHORT: &str = ".short";
const FRIENDLY_THRESHOLD: f64 = 3.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
const SOON_MINUTES: i32 = 60;
const ASSET: &str = "asset_uri";
const AMOUNT_ICON: &str = "special_amount_icon";
const AMOUNT_PARTS: [&str; 4] = [AMOUNT_ICON, "special_amount_title", "special_amount_content", "special_breakdown_link"];
const PAYDAY_PARTS: [&str; 3] = ["special_breakdown_link", "special_content", POSTIT];
const HTML_CAPTIONS: [(&str, &str); 2] = [("general_info", "hccenter.general.info"), ("gift_info", "hccenter.gift.info")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Payday,
    Breakdown,
    Benefits,
    Gifts,
    Buy,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        "special_infolink" => Some(Click::Payday),
        "special_breakdown_link" => Some(Click::Breakdown),
        "general_infolink" => Some(Click::Benefits),
        "btn_gift" => Some(Click::Gifts),
        "btn_buy" => Some(Click::Buy),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payday {
    Enabled,
    Disabled,
}

pub struct Facts<'a> {
    pub kickback: Option<&'a KickbackInfo>,
    pub purse: &'a Subscription,
    pub gifts: i32,
    pub badge: Option<&'a str>,
    pub now: f64,
}

pub struct CenterView {
    pub dialog: Dialog,
    payday: Payday,
    html: HtmlTexts,
    gift_info: String,
}

pub struct Writer<'a> {
    pub ui: &'a UiContent,
    pub cache: &'a mut TextCache,
    pub gamedata: &'a Gamedata,
}

impl Writer<'_> {
    fn text(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_else(|| key.to_string())
    }

    fn duration(&self, seconds: f64) -> String {
        friendly_text(|key| self.gamedata.texts.get(key), seconds, SHORT, FRIENDLY_THRESHOLD)
    }

    fn status_info(&self, status: ClubStatus, facts: &Facts, kickback: &KickbackInfo) -> String {
        let minutes = facts.purse.minutes_until_expiration(facts.now);
        self.text(&format!("hccenter.status.{}.info", status.key()))
            .fill_param("timeleft", &self.duration(f64::from(minutes) * SECONDS_PER_MINUTE))
            .fill_param("joindate", &kickback.first_subscription_date)
            .fill_param("streakduration", &self.duration(f64::from(kickback.current_streak) * SECONDS_PER_DAY))
    }
}

fn show_badge(node: &mut Node, code: &str) {
    node.vars.insert(ASSET.into(), badge_url(code).into());
}

impl CenterView {
    pub fn new(writer: &mut Writer, payday: Payday) -> Self {
        let mut root = writer.ui.club.center.root.clone();
        if payday == Payday::Disabled {
            for name in PAYDAY_PARTS {
                root.take(name);
            }
        }
        let mut window = Window::new(root);
        for name in AMOUNT_PARTS.into_iter().chain(["special_time_content", "btn_earn"]) {
            window.show(name, false);
        }
        if let Some(avatar) = window.node_mut(AVATAR) {
            avatar.kind = "bitmap".into();
            avatar.clipping = false;
        }
        if let Some(icon) = window.node_mut(AMOUNT_ICON).filter(|n| n.var(ASSET).is_some_and(|a| writer.ui.url(a).is_none())) {
            icon.vars.remove(ASSET);
        }
        let mut html = HtmlTexts::default();
        for (name, key) in HTML_CAPTIONS {
            let text = writer.text(key);
            html.set(&mut window, writer.ui, writer.cache, name, &text);
        }
        crate::windows::autosize(&mut window, writer.ui, writer.cache);
        Self { dialog: Dialog::new(window), payday, html, gift_info: String::new() }
    }

    pub fn populate(&mut self, writer: &mut Writer, facts: &Facts) {
        let window = &mut self.dialog.window;
        let status = facts.purse.status();
        window.caption("status_title", writer.text(&format!("hccenter.status.{}", status.key())));
        window.show("gift_content", facts.kickback.is_some());
        if let Some(kickback) = facts.kickback {
            let info = writer.status_info(status, facts, kickback);
            self.html.set(window, writer.ui, writer.cache, "status_info", &info);
            if let (Some(code), Some(node)) = (facts.badge, window.node_mut(BADGE)) {
                show_badge(node, code);
            }
            if self.payday == Payday::Enabled {
                Self::show_payday(window, writer, kickback);
            }
            self.show_buttons(writer, status, facts.gifts);
        }
        crate::windows::autosize(&mut self.dialog.window, writer.ui, writer.cache);
        self.clear_gift_button(writer);
    }

    fn clear_gift_button(&mut self, writer: &mut Writer) {
        let window = &mut self.dialog.window;
        let Some(button) = window.root.find("btn_gift").map(|button| button.rect.x) else { return };
        let Some(info) = window.node_mut("gift_info").filter(|info| info.rect.x + info.rect.w > button) else { return };
        info.rect.w = button - info.rect.x;
        self.html.set(window, writer.ui, writer.cache, "gift_info", &self.gift_info);
    }

    fn show_payday(window: &mut Window, writer: &Writer, kickback: &KickbackInfo) {
        let time = if kickback.minutes_until_payday < SOON_MINUTES {
            writer.text("hccenter.special.time.soon")
        } else {
            writer.duration(f64::from(kickback.minutes_until_payday) * SECONDS_PER_MINUTE)
        };
        window.caption("special_time_content", time);
        window.show("special_time_content", true);
        let reward = kickback.reward();
        if reward > 0 {
            for name in AMOUNT_PARTS {
                window.show(name, true);
            }
            window.caption("special_amount_content", writer.text("hccenter.special.sum").fill_param("credits", &reward.to_string()));
        }
    }

    fn show_buttons(&mut self, writer: &mut Writer, status: ClubStatus, gifts: i32) {
        let window = &mut self.dialog.window;
        let active = status == ClubStatus::Active;
        let (button, info) = if active && gifts > 0 {
            let info = writer.text("hccenter.unclaimedgifts").fill_param("unclaimedgifts", &gifts.to_string());
            ("hccenter.btn.gifts.redeem", info)
        } else {
            ("hccenter.btn.gifts.view", writer.text("hccenter.gift.info"))
        };
        self.html.set(window, writer.ui, writer.cache, "gift_info", &info);
        self.gift_info = info;
        let buy = if active { "hccenter.btn.extend" } else { "hccenter.btn.buy" };
        for (name, key) in [("btn_gift", button), ("btn_buy", buy)] {
            if let Some(node) = window.node_mut(name) {
                node.set_caption(&writer.text(key));
            }
        }
    }

    pub fn click(&self, ui: &ui::desktop::Frame, x: i32, y: i32) -> Option<Click> {
        self.dialog.clicked(ui, x, y).as_deref().and_then(classify)
    }

    pub fn link_at(&self, ui: &ui::desktop::Frame, x: i32, y: i32) -> Option<String> {
        self.dialog.window.accepts(ui, x, y).then(|| self.html.link_at(&self.dialog.window, x, y)).flatten()
    }

    pub fn breakdown_anchor(&self) -> Option<Rect> {
        self.dialog.window.rect_of(POSTIT)
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame, avatar: &[Quad]) {
        let window = &mut self.dialog.window;
        let texts = self.html.quads(window, &mut state.text);
        let slots = [(AVATAR, avatar)];
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .with_content(texts)
            .window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_the_center_actions() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["hc_center", "special_content", "special_infolink"])), Some(Click::Payday));
        assert_eq!(classify(&path(&["hc_center", "btn_buy", "label"])), Some(Click::Buy));
        assert_eq!(classify(&path(&["hc_center", "header_button_close"])), Some(Click::Close));
        assert_eq!(classify(&path(&["hc_center", "btn_earn"])), None);
    }
}
