use render::{Clip, DrawList, Quad, TexRect};

use super::button::{self, Button};
use super::card;
use super::localization::Localization;
use super::prelude::{GREEN, INPUT_FIELD, LOGO, RED};
use crate::windows::slices::NineSplit;
use super::token;
use crate::engine::assets::AssetStore;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};

pub const CARD_WIDTH: f32 = 420.0;
pub const PADDING: f32 = 32.0;
pub const SCREEN_MARGIN: f32 = 16.0;
const LOGO_GAP: f32 = 16.0;
const TITLE_GAP: f32 = 20.0;
const CAPTION_GAP: f32 = 8.0;
const INPUT_HEIGHT: f32 = 31.0;
const INPUT_INSET: f32 = 16.0;
const INPUT_MARGIN: f32 = 30.0;
const BUTTON_GAP: f32 = 24.0;
const BETWEEN_BUTTONS: f32 = 20.0;
const LINK_GAP: f32 = 14.0;
const BOTTOM: f32 = 22.0;
const FOCUS_RING: f32 = 2.0;
const GUTTER: f32 = 2.0;
pub const THICK: Antialias = Antialias::Advanced { sharpness: 0, thickness: 50 };
const INPUT_SLICES: NineSplit = NineSplit { widths: [10, 310, 10], heights: [5, 21, 5] };
const PASSWORD: char = '*';

const TITLE: &str = "connection.login.title";
const PROMPT: &str = "connection.login.code.prompt";
const CAPTION: &str = "connection.login.useTicket";
const PLAY: &str = "connection.login.play";
const CANCEL: &str = "generic.cancel";
const CLOSE: &str = "generic.close";

pub const TITLE_STYLE: Style = Style::new(FontFace::Ubuntu, 32, 0xFFFFFF).with_antialias(THICK);
const CAPTION_STYLE: Style = Style::new(FontFace::Ubuntu, 16, 8309486).with_antialias(THICK);
const FIELD_STYLE: Style = Style::new(FontFace::UbuntuBold, 18, 6710886);
const LINK_STYLE: Style = Style::new(FontFace::UbuntuBold, 14, 0x8FA9C2);
const LINK_HOVER: u32 = 0xFFFFFF;
const FOCUS_COLOR: u32 = 8309486;
const FOCUS_ALPHA: u8 = 160;
const PROMPT_ALPHA: u8 = 204;

pub enum Action {
    Play,
    Cancel,
    Close,
}

#[derive(Default, Clone, Copy)]
struct Layout {
    x: f32,
    y: f32,
    height: f32,
    logo: f32,
    title: f32,
    caption: f32,
    input: f32,
    play: f32,
    link: f32,
    link_width: f32,
    link_height: f32,
}

pub struct SsoTokenView {
    text: String,
    play: Button,
    cancel: Button,
    link_hover: bool,
    link_pressed: bool,
    layout: Layout,
}

pub fn snap(x: f32) -> f32 {
    (x + 0.5).floor()
}

fn inner_width() -> f32 {
    CARD_WIDTH - PADDING * 2.0
}

impl SsoTokenView {
    pub fn new() -> Self {
        let cancel = Button::enabled(PADDING);
        Self { text: String::new(), play: Button::default(), cancel, link_hover: false, link_pressed: false, layout: Layout::default() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: String, localization: &mut Localization) {
        if text == self.text {
            return;
        }
        self.text = text;
        match token::validate(&self.text) {
            Some(token) => {
                localization.load(&token.environment);
                self.play.active = true;
            }
            None => self.play.active = false,
        }
    }

    pub fn bottom(&self) -> f32 {
        self.layout.y + self.layout.height
    }

    pub fn can_play(&self) -> bool {
        self.play.active
    }

    pub fn deactivate(&mut self) {
        self.play.active = false;
    }

    fn local(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x - self.layout.x, y - self.layout.y)
    }

    fn link_x(&self) -> f32 {
        snap((CARD_WIDTH - self.layout.link_width) / 2.0)
    }

    fn link_contains(&self, point: (f32, f32)) -> bool {
        let (x, y) = self.local(point);
        let left = self.link_x();
        (left..left + self.layout.link_width).contains(&x) && (self.layout.link..self.layout.link + self.layout.link_height).contains(&y)
    }

    pub fn input_contains(&self, point: (f32, f32)) -> bool {
        let (x, y) = self.local(point);
        (PADDING..PADDING + inner_width()).contains(&x) && (self.layout.input..self.layout.input + INPUT_HEIGHT).contains(&y)
    }

    pub fn hover(&mut self, point: (f32, f32)) {
        let p = self.local(point);
        self.play.hover(p, self.layout.play);
        self.cancel.hover(p, self.layout.play);
        self.link_hover = self.link_contains(point);
    }

    pub fn press(&mut self, point: (f32, f32)) {
        let p = self.local(point);
        self.play.press(p, self.layout.play);
        self.cancel.press(p, self.layout.play);
        self.link_pressed = self.link_contains(point);
    }

    pub fn release(&mut self, point: (f32, f32)) -> Option<Action> {
        let p = self.local(point);
        let play = self.play.release(p, self.layout.play);
        let cancel = self.cancel.release(p, self.layout.play);
        let close = std::mem::take(&mut self.link_pressed) && self.link_contains(point);
        if play {
            Some(Action::Play)
        } else if cancel {
            Some(Action::Cancel)
        } else if close {
            Some(Action::Close)
        } else {
            None
        }
    }

    fn arrange(&mut self, text: &mut TextCache, localization: &Localization, logo: Option<TexRect>, (w, h): (u32, u32)) {
        let logo_h = logo.map_or(0.0, |t| t.h as f32);
        let link = localization.text(CLOSE);
        let mut l = Layout { logo: PADDING, ..Layout::default() };
        l.title = l.logo + logo_h + LOGO_GAP;
        l.caption = l.title + text.line_height(TITLE_STYLE) + TITLE_GAP;
        l.input = l.caption + text.line_height(CAPTION_STYLE) + CAPTION_GAP;
        l.play = l.input + INPUT_HEIGHT + BUTTON_GAP;
        l.link = l.play + button::HEIGHT + LINK_GAP;
        l.link_width = text.width(LINK_STYLE, &link);
        l.link_height = text.line_height(LINK_STYLE);
        l.height = l.link + l.link_height + BOTTOM;
        l.x = snap(((w as f32 - CARD_WIDTH) / 2.0).max(SCREEN_MARGIN));
        l.y = card::top(h as f32, l.height);
        self.layout = l;
        self.cancel.w = button::natural_width(text, &localization.text(CANCEL)).min((inner_width() - BETWEEN_BUTTONS) / 2.0);
        self.play.x = PADDING + self.cancel.w + BETWEEN_BUTTONS;
        self.play.w = inner_width() - self.cancel.w - BETWEEN_BUTTONS;
    }

    fn centred(&self, text: &mut TextCache, out: &mut DrawList, style: Style, y: f32, caption: &str) {
        let x = snap(self.layout.x + (CARD_WIDTH - text.width(style, caption)) / 2.0);
        text.draw(out, style, x, y, caption);
    }

    pub fn draw(
        &mut self,
        out: &mut DrawList,
        (text, assets, white): (&mut TextCache, &AssetStore, TexRect),
        screen: (u32, u32),
        localization: &Localization,
        focused: bool,
    ) {
        if !text.is_ready(FontFace::Ubuntu) || !text.is_ready(FontFace::UbuntuBold) {
            return;
        }
        let logo = assets.peek_image(LOGO.key);
        self.arrange(text, localization, logo, screen);
        let l = self.layout;
        card::draw(out, white, (l.x, l.y, CARD_WIDTH, l.height));
        if let Some(tex) = logo {
            out.push(Quad::sprite(tex, snap(l.x + (CARD_WIDTH - tex.w as f32) / 2.0), l.y + l.logo, false));
        }
        self.centred(text, out, TITLE_STYLE, l.y + l.title, &localization.text(TITLE));
        let left = l.x + PADDING;
        text.draw(out, CAPTION_STYLE, left, l.y + l.caption, &localization.text(CAPTION));
        let input_y = l.y + l.input;
        if focused {
            let ring = (left - FOCUS_RING, input_y - FOCUS_RING, inner_width() + FOCUS_RING * 2.0, INPUT_HEIGHT + FOCUS_RING * 2.0);
            crate::windows::shapes::outline(out, white, ring, FOCUS_RING, FOCUS_COLOR, FOCUS_ALPHA);
        }
        if let Some(tex) = assets.peek_image(INPUT_FIELD.key) {
            INPUT_SLICES.draw(out, tex, left, input_y, inner_width(), INPUT_HEIGHT);
        }
        self.draw_field(out, text, (left + INPUT_INSET, input_y), &localization.text(PROMPT), focused);
        for (button, skins, caption) in [(&self.cancel, &RED, CANCEL), (&self.play, &GREEN, PLAY)] {
            button.draw(out, (text, assets), skins, (l.x, l.y + l.play), &localization.text(caption));
        }
        let link = Style { color: if self.link_hover { LINK_HOVER } else { LINK_STYLE.color }, ..LINK_STYLE };
        text.draw(out, link, l.x + self.link_x(), l.y + l.link, &localization.text(CLOSE));
    }

    fn draw_field(&self, out: &mut DrawList, text: &mut TextCache, (x, frame_y): (f32, f32), prompt: &str, focused: bool) {
        let th = text.line_height(FIELD_STYLE);
        let field_h = th + 2.0 * GUTTER;
        let y = frame_y + ((INPUT_HEIGHT - field_h) / 2.0).trunc();
        let width = inner_width() - INPUT_MARGIN;
        if self.text.is_empty() {
            let style = Style { alpha: PROMPT_ALPHA, ..FIELD_STYLE };
            text.draw(out, style, x + GUTTER, y + GUTTER, prompt);
        }
        let shown: String = std::iter::repeat_n(PASSWORD, self.text.chars().count()).collect();
        let clip = Clip::Rect { x, y, w: width, h: field_h };
        let start = out.quads.len();
        if !focused {
            let tw = text.width(FIELD_STYLE, &shown);
            let scroll = (tw - (width - 2.0 * GUTTER)).max(0.0).ceil();
            text.draw(out, FIELD_STYLE, x + GUTTER - scroll, y + GUTTER, &shown);
        } else {
            crate::windows::draw_edited_line(text, out, FIELD_STYLE, (x, y, width, field_h), &shown);
        }
        for quad in &mut out.quads[start..] {
            quad.clip = clip;
        }
    }
}
