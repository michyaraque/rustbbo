use assets::gamedata::Variables;
use proto::messages::{UI_CONFIRMATION, UI_NOTIFICATION, UI_WARNING, WiredUiConfiguration};
use render::Quad;
use ui::window::{Context, Window};

use super::inputs::{CLOSE, PRIMARY, SECONDARY};
use crate::chat::markup::{Look, Markup, Piece, parse};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::html_texts::HtmlTexts;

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
const BODY: &str = "body";

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_else(|| key.to_string())
}

fn plain_body(pieces: Vec<Piece>) -> String {
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Text(t, _) => out.push_str(&t),
            Piece::Break => out.push('\n'),
            Piece::Tab | Piece::MeasuredTab => {}
        }
    }
    out
}

fn tagged(open: &str, close: &str, text: &str) -> String {
    format!("<{open}>{text}</{close}>")
}

fn html_body(pieces: &[Piece]) -> Option<String> {
    let styled = |piece: &Piece| matches!(piece, Piece::Text(_, look) if *look != Look::default());
    if !pieces.iter().any(styled) {
        return None;
    }
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Text(text, look) => {
                let mut text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                for (on, tag) in [(look.bold, "b"), (look.italic, "i"), (look.underline, "u")] {
                    if on {
                        text = tagged(tag, tag, &text);
                    }
                }
                if let Some(color) = look.color {
                    text = tagged(&format!("font color=\"#{color:06x}\""), "font", &text);
                }
                out.push_str(&text);
            }
            Piece::Break => out.push_str("<br>"),
            Piece::Tab | Piece::MeasuredTab => {}
        }
    }
    Some(out)
}

pub struct Dialog {
    pub window: Window,
    pub data: WiredUiConfiguration,
    max_single: i32,
    body: HtmlTexts,
}

impl Dialog {
    pub fn new(ui: &UiContent) -> Self {
        let mut window = Window::new(ui.wired_ui.dialog.root.clone()).in_context(Context::Widgets);
        window.visible = false;
        Self { window, data: WiredUiConfiguration::default(), max_single: 0, body: HtmlTexts::default() }
    }

    pub fn show(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, data: WiredUiConfiguration, screen: (i32, i32)) {
        self.data = data;
        self.render(ui, texts, cache);
        self.typeset_body(ui, cache);
        self.window.center(screen);
        self.window.visible = true;
    }

    pub fn preview(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, data: &WiredUiConfiguration, max_single: i32) {
        self.data = data.clone();
        self.max_single = max_single;
        self.render(ui, texts, cache);
        self.window.visible = true;
    }

    fn body_color(&self) -> u32 {
        let color = self.window.root.find(BODY).and_then(|body| body.var("text_color"));
        color.and_then(|color| u32::from_str_radix(color.trim_start_matches("0x"), 16).ok()).unwrap_or(BLACK)
    }

    fn typeset_body(&mut self, ui: &UiContent, cache: &mut TextCache) {
        self.body = HtmlTexts::default();
        if let Some(html) = html_body(&parse(&self.data.body, Markup::Tags, self.body_color())) {
            self.body.set(&mut self.window, ui, cache, BODY, &html);
            self.window.arrange();
        }
    }

    pub fn painted(&mut self, cache: &mut TextCache) -> (&mut Window, &[Quad]) {
        let texts = self.body.quads(&self.window, cache);
        (&mut self.window, texts)
    }

    fn render(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache) {
        let body_color = self.body_color();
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
        if let Some(body) = w.root.find_mut(BODY) {
            body.vars.insert("auto_size".into(), "left".into());
            body.caption = plain_body(parse(&d.body, Markup::Tags, body_color));
        }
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
        let plain = |body: &str| plain_body(parse(body, Markup::Tags, BLACK));
        assert_eq!(plain("plain"), "plain");
        assert_eq!(plain("[b]bold[/b] text"), "bold text");
    }

    #[test]
    fn styled_bodies_become_html_and_plain_ones_do_not() {
        let html = |body: &str| html_body(&parse(body, Markup::Tags, BLACK));
        assert_eq!(html("1 < 2"), None);
        assert_eq!(html("[b]a & b[/b] c\rd").as_deref(), Some("<b>a &amp; b</b> c<br>d"));
        assert_eq!(html("[red]x[/red]").as_deref(), Some("<font color=\"#8b1919\">x</font>"));
    }
}
