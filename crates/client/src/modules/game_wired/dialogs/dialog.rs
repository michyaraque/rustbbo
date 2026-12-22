use assets::gamedata::Variables;
use proto::messages::{UI_CONFIRMATION, UI_NOTIFICATION, UI_WARNING, WiredUiConfiguration};
use ui::window::{Context, Window};

use super::inputs::{CLOSE, PRIMARY, SECONDARY};
use crate::chat::markup::{Markup, Piece, parse};
use crate::content::UiContent;
use crate::engine::text::TextCache;

const NOTIFICATION_COLOR: u32 = 0x72C681;
const WARNING_COLOR: u32 = 0xFFCC48;
const CONFIRMATION_COLOR: u32 = 0x4DA7D1;
const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;
const SIDE_MARGIN: i32 = 16;
const BODY_SCROLLBAR: i32 = 18;
const SINGLE_MIN_WIDTH: i32 = 160;
const SINGLE_PADDING: i32 = 24;
const DOUBLE_GAP: i32 = 10;

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_else(|| key.to_string())
}

pub fn plain_body(body: &str, color: u32) -> String {
    let mut out = String::new();
    for piece in parse(body, Markup::Tags, color) {
        match piece {
            Piece::Text(t, _) => out.push_str(&t),
            Piece::Break => out.push('\n'),
            Piece::Tab | Piece::MeasuredTab => {}
        }
    }
    out
}

pub struct Dialog {
    pub window: Window,
    pub data: WiredUiConfiguration,
    max_single: i32,
}

impl Dialog {
    pub fn new(ui: &UiContent) -> Self {
        let mut window = Window::new(ui.wired_ui.dialog.root.clone()).in_context(Context::Widgets);
        window.visible = false;
        Self { window, data: WiredUiConfiguration::default(), max_single: 0 }
    }

    pub fn show(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, data: WiredUiConfiguration, screen: (i32, i32)) {
        self.data = data;
        self.render(ui, texts, cache);
        self.window.center(screen);
        self.window.visible = true;
    }

    pub fn preview(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, data: &WiredUiConfiguration, max_single: i32) {
        self.data = data.clone();
        self.max_single = max_single;
        self.render(ui, texts, cache);
        self.window.visible = true;
    }

    fn render(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache) {
        let d = &self.data;
        let (warning, confirmation) = (d.kind == UI_WARNING, d.kind == UI_CONFIRMATION);
        let color = match d.kind {
            UI_NOTIFICATION => NOTIFICATION_COLOR,
            UI_WARNING => WARNING_COLOR,
            _ => CONFIRMATION_COLOR,
        };
        let w = &mut self.window;
        w.root.colorize(color);
        let icon = match d.kind {
            UI_NOTIFICATION => "dialog_icons_information",
            UI_WARNING => "dialog_icons_warning",
            _ => "dialog_icons_confirmation",
        };
        if let Some(n) = w.root.find_mut("header_icon") {
            n.vars.insert("asset_uri".into(), icon.into());
        }
        if let Some(title) = w.root.find_tag_mut("_TITLE") {
            title.vars.insert("text_color".into(), format!("0x{:06x}", if warning { BLACK } else { WHITE }).into());
        }
        let title = if d.title.is_empty() { text(texts, &format!("wired.ui.default.title.{}", d.kind)) } else { d.title.clone() };
        w.caption("message_title", title);
        let body_color = w.root.find("body").and_then(|b| b.var("text_color")).and_then(|c| u32::from_str_radix(c.trim_start_matches("0x"), 16).ok()).unwrap_or(BLACK);
        w.caption("body", plain_body(&d.body, body_color));
        w.show("single_buttons", !d.show_secondary_button);
        w.show("double_buttons", d.show_secondary_button);
        let primary = if d.primary_button_label.is_empty() { text(texts, &format!("wired.ui.default.primary.{}", d.kind)) } else { d.primary_button_label.clone() };
        let secondary =
            if d.secondary_button_label.is_empty() { text(texts, &format!("wired.ui.default.secondary.{}", d.kind)) } else { d.secondary_button_label.clone() };
        for (name, caption) in [("single_button", &primary), ("primary_button", &primary), ("secondary_button", &secondary)] {
            if let Some(button) = w.root.find_mut(name) {
                button.set_caption(caption);
            }
        }
        for name in ["single_button", "primary_button"] {
            let Some(button) = w.root.find_mut(name) else { continue };
            button.colorize(if confirmation || warning { color } else { WHITE });
            if let Some(label) = button.find_mut("_BTN_TEXT") {
                label.vars.insert("text_style".into(), if confirmation || warning { "button_shiny_bold" } else { "button_shiny_regular" }.into());
                label.vars.insert("text_color".into(), format!("0x{:06x}", if confirmation { WHITE } else { BLACK }).into());
            }
        }
        crate::windows::autosize(w, ui, cache);
        self.layout(ui, cache);
    }

    fn layout(&mut self, ui: &UiContent, cache: &mut TextCache) {
        let w = &mut self.window;
        let e = w.root.find_tag("_CONTENT").map_or(0, |c| c.rect.w);
        let t = e - 2 * SIDE_MARGIN;
        for (name, width) in [("body_scroll", t), ("message_title", t), ("body", t - BODY_SCROLLBAR), ("separator", e), ("single_buttons", e), ("double_buttons", e)] {
            if let Some(n) = w.root.find_mut(name) {
                let h = n.rect.h;
                n.resize(width, h);
            }
        }
        let label = w.root.find("single_button").and_then(|b| b.find("_BTN_TEXT")).map_or(0, |l| crate::windows::text_width(ui, cache, l));
        let limit = if self.max_single > 0 { t.min(self.max_single) } else { t };
        let single = limit.min(SINGLE_MIN_WIDTH.max(label + SINGLE_PADDING));
        let half = (t - DOUBLE_GAP) / 2;
        for (name, width, x) in [("single_button", single, (e - single) / 2), ("secondary_button", half, SIDE_MARGIN), ("primary_button", half, e - SIDE_MARGIN - half)] {
            if let Some(b) = w.root.find_mut(name) {
                b.width_limits = (width, width);
                let h = b.rect.h;
                b.resize(width, h);
                b.rect.x = x;
            }
        }
        w.arrange();
    }

    pub fn clicked(&self, path: &[String]) -> Option<&'static str> {
        let has = |name: &str| path.iter().any(|p| p == name);
        if has("header_button_close") {
            Some(CLOSE)
        } else if has("primary_button") || has("single_button") {
            Some(PRIMARY)
        } else if has("secondary_button") {
            Some(SECONDARY)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_dropped_from_the_body_text() {
        assert_eq!(plain_body("plain", 0), "plain");
        assert_eq!(plain_body("[b]bold[/b] text", 0), "bold text");
    }
}
