use render::{Clip, DrawList, Quad, TexRect};

use super::button::{self, Button};
use super::localization::Localization;
use super::prelude::{GREEN, INPUT_FIELD, RED};
use super::slices::NineSplit;
use super::token;
use crate::engine::assets::AssetStore;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};

const AREA_WIDTH: f32 = 640.0;
const LOGO_AREA_HEIGHT: f32 = 50.0;
const MARGIN: f32 = 5.0;
const CENTRE_SLACK: f32 = 20.0;
const TOKEN_Y: f32 = 100.0;
const FRAME_Y: f32 = 25.0;
const CAPTION_GAP: f32 = 8.0;
const INPUT_HEIGHT: f32 = 31.0;
const INPUT_INSET: f32 = 16.0;
const INPUT_MARGIN: f32 = 30.0;
const BUTTON_Y: f32 = 300.0;
const BUTTON_GAP: f32 = 20.0;
const GUTTER: f32 = 2.0;
const THICK: Antialias = Antialias::Advanced { sharpness: 0, thickness: 50 };
const INPUT_SLICES: NineSplit = NineSplit { widths: [10, 310, 10], heights: [5, 21, 5] };
const PASSWORD: char = '*';

const TITLE: &str = "connection.login.title";
const PROMPT: &str = "connection.login.code.prompt";
const CAPTION: &str = "connection.login.useTicket";
const PLAY: &str = "connection.login.play";
const CANCEL: &str = "generic.cancel";

const TITLE_STYLE: Style = Style::new(FontFace::Ubuntu, 40, 0xFFFFFF).with_antialias(THICK);
const CAPTION_STYLE: Style = Style::new(FontFace::Ubuntu, 24, 8309486).with_antialias(THICK);
const FIELD_STYLE: Style = Style::new(FontFace::UbuntuBold, 18, 6710886);
const PROMPT_ALPHA: u8 = 204;

pub enum Action {
    Play,
    Cancel,
}

pub struct SsoTokenView {
    localization: Localization,
    text: String,
    save: Button,
    cancel: Button,
    aligned: bool,
    main_x: Option<(u32, f32)>,
}

fn snap(x: f32) -> f32 {
    (x + 0.5).floor()
}

impl SsoTokenView {
    pub fn new(localization: Localization) -> Self {
        Self { localization, text: String::new(), save: Button::new(false), cancel: Button::new(true), aligned: false, main_x: None }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: String) {
        if text == self.text {
            return;
        }
        self.text = text;
        match token::validate(&self.text) {
            Some(token) => {
                self.localization.load(&token.environment);
                self.save.active = true;
            }
            None => self.save.active = false,
        }
    }

    pub fn can_play(&self) -> bool {
        self.save.active
    }

    pub fn deactivate(&mut self) {
        self.save.active = false;
    }

    fn origin(&self) -> (f32, f32) {
        (snap(self.main_x.map_or(MARGIN, |(_, x)| x)), LOGO_AREA_HEIGHT + LOGO_AREA_HEIGHT)
    }

    fn local(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (ox, oy) = self.origin();
        (x - ox, y - oy)
    }

    pub fn input_contains(&self, point: (f32, f32)) -> bool {
        let (x, y) = self.local(point);
        let top = TOKEN_Y + FRAME_Y;
        (0.0..AREA_WIDTH).contains(&x) && (top..top + INPUT_HEIGHT).contains(&y)
    }

    pub fn hover(&mut self, point: (f32, f32)) {
        let p = self.local(point);
        self.save.hover(p, BUTTON_Y);
        self.cancel.hover(p, BUTTON_Y);
    }

    pub fn press(&mut self, point: (f32, f32)) {
        let p = self.local(point);
        self.save.press(p, BUTTON_Y);
        self.cancel.press(p, BUTTON_Y);
    }

    pub fn release(&mut self, point: (f32, f32)) -> Option<Action> {
        let p = self.local(point);
        let play = self.save.release(p, BUTTON_Y);
        let cancel = self.cancel.release(p, BUTTON_Y);
        if play {
            Some(Action::Play)
        } else if cancel {
            Some(Action::Cancel)
        } else {
            None
        }
    }

    fn layout(&mut self, text: &mut TextCache, screen_width: u32) {
        let style = Style::new(FontFace::UbuntuBold, button::TEXT_SIZE, button::TEXT);
        let width = |text: &mut TextCache, key: &str, l: &Localization| snap(text.width(style, &l.text(key)) + button::PADDING);
        self.save.w = width(text, PLAY, &self.localization);
        self.cancel.w = width(text, CANCEL, &self.localization);
        if !self.aligned {
            self.aligned = true;
            self.save.x = AREA_WIDTH - self.save.w;
            self.cancel.x = self.save.x - BUTTON_GAP - self.cancel.w;
        }
        if self.main_x.is_none_or(|(w, _)| w != screen_width) {
            let left = self.cancel.x.min(0.0);
            let right = (self.save.x + self.save.w).max(AREA_WIDTH);
            let span = right - left + CENTRE_SLACK;
            let w = screen_width as f32;
            let x = if w > span { ((w - span) / 2.0).max(MARGIN) } else { MARGIN };
            self.main_x = Some((screen_width, x));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, out: &mut DrawList, text: &mut TextCache, assets: &AssetStore, white: TexRect, screen_width: u32, focused: bool) {
        if !text.is_ready(FontFace::Ubuntu) || !text.is_ready(FontFace::UbuntuBold) {
            return;
        }
        self.layout(text, screen_width);
        let (ox, oy) = self.origin();
        text.draw(out, TITLE_STYLE, ox + GUTTER, oy + GUTTER, &self.localization.text(TITLE));
        let frame_y = oy + TOKEN_Y + FRAME_Y;
        let caption_y = frame_y - (CAPTION_STYLE.size as f32 + CAPTION_GAP);
        text.draw(out, CAPTION_STYLE, ox + GUTTER, caption_y + GUTTER, &self.localization.text(CAPTION));
        if let Some(tex) = assets.peek_image(INPUT_FIELD.key) {
            INPUT_SLICES.draw(out, tex, ox, frame_y, AREA_WIDTH, INPUT_HEIGHT);
        }
        self.draw_field(out, text, white, (ox + INPUT_INSET, frame_y), focused);
        let top = oy + BUTTON_Y;
        for (b, skins, key) in [(&self.cancel, &RED, CANCEL), (&self.save, &GREEN, PLAY)] {
            if let Some(tex) = assets.peek_image(b.skin(skins)) {
                button::GRID.draw(out, tex, ox + b.x, top, b.w, button::HEIGHT);
            }
            let style = Style::new(FontFace::UbuntuBold, button::TEXT_SIZE, b.text_colour());
            let caption = self.localization.text(key);
            let (tw, th) = (text.width(style, &caption), text.line_height(style));
            let x = ox + b.x + (b.w - tw) / 2.0 - GUTTER;
            let y = top + (button::HEIGHT - th) / 2.0 - GUTTER;
            text.draw(out, style, snap(x) + GUTTER, snap(y) + GUTTER, &caption);
        }
    }

    fn draw_field(&self, out: &mut DrawList, text: &mut TextCache, white: TexRect, (x, frame_y): (f32, f32), focused: bool) {
        let th = text.line_height(FIELD_STYLE);
        let field_h = th + 2.0 * GUTTER;
        let y = frame_y + ((INPUT_HEIGHT - field_h) / 2.0).trunc();
        let width = AREA_WIDTH - INPUT_MARGIN;
        if self.text.is_empty() {
            let prompt = Style { alpha: PROMPT_ALPHA, ..FIELD_STYLE };
            text.draw(out, prompt, x + GUTTER, y + GUTTER, &self.localization.text(PROMPT));
        }
        let shown: String = std::iter::repeat_n(PASSWORD, self.text.chars().count()).collect();
        let tw = text.width(FIELD_STYLE, &shown);
        let scroll = (tw - (width - 2.0 * GUTTER)).max(0.0).ceil();
        let clip = Clip::Rect { x, y, w: width, h: field_h };
        let start = out.quads.len();
        text.draw(out, FIELD_STYLE, x + GUTTER - scroll, y + GUTTER, &shown);
        if focused && text.caret_visible {
            out.push(Quad::sprite(white, snap(x + GUTTER + tw - scroll), y + GUTTER, false).scaled(1.0, th).tint(FIELD_STYLE.color, 255));
        }
        for quad in &mut out.quads[start..] {
            quad.clip = clip;
        }
    }
}
