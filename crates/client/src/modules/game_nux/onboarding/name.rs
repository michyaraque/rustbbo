use proto::messages::NameResult;
use render::{Clip, DrawList, Quad, TexRect};

use super::art::{ALERT_BOX, BALLOON, FIELD, FIELD_ERROR, NAME_ALERT, NAME_OK};
use super::ink::{self, BODY, WHITE};
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::host::State;
use crate::windows::draw_edited_line;
use crate::windows::slices::{NineSplit, Scale9};

pub const FIELD_WIDTH: f32 = 330.0;
pub const FIELD_HEIGHT: f32 = 31.0;
const IDLE_SECONDS: f32 = 0.5;
const FIELD_SLICES: NineSplit = NineSplit { widths: [10, 310, 10], heights: [5, 21, 5] };
const TEXT_INSET: f32 = 16.0;
const TEXT_MARGIN: f32 = 30.0;
const TEXT_STYLE: Style = Style::new(FontFace::UbuntuBold, 18, 0x66_6666);
const ICON_MARGIN: f32 = 7.0;
const ERROR_STYLE: Style = Style::new(FontFace::Ubuntu, 10, WHITE);
const ERROR_SLICES: Scale9 = Scale9 { left: 3, top: 3, width: 5, height: 5 };
const ERROR_TOP: f32 = FIELD_HEIGHT + 4.0;
const ERROR_HEIGHT: f32 = FIELD_HEIGHT - 11.0;
const ERROR_PADDING: f32 = 20.0;
const TIPS_STYLE: Style = Style::new(FontFace::Ubuntu, 18, BODY);
const TIPS_SLICES: NineSplit = NineSplit { widths: [5, 4, 5], heights: [11, 1, 5] };
const TIPS_COLOR: u32 = 995_918;
const TIPS_TOP: f32 = 90.0;
const TIPS_SIZE: (f32, f32) = (295.0, 230.0);
const TIPS_ARROW: f32 = 10.0;
const TIPS_WIDTH: f32 = 250.0;
const TIPS_FIRST_WIDTH: f32 = 298.0;
const TIPS_GAP: f32 = 20.0;
const DOTS: usize = 8;
const DOT_RADIUS: f32 = 8.0;
const DOT_ROWS: [(f32, f32, f32, f32); 3] = [(1.0, 0.0, 2.0, 1.0), (0.0, 1.0, 4.0, 2.0), (1.0, 3.0, 2.0, 1.0)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Accepted,
    Refused,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Texts {
    prompt: String,
    tips: [String; 2],
}

#[derive(Debug)]
pub struct NameDialog {
    text: String,
    texts: Texts,
    touched: bool,
    verdict: Verdict,
    error: Option<String>,
    field_error: bool,
    waiting: bool,
    pub tips: bool,
    idle: Option<f32>,
}

fn complaint(result: NameResult) -> Option<(&'static str, &'static str)> {
    match result {
        NameResult::TooLong => Some(("rename.error.too_long", "OOPS! YOUR NAME'S TOO LONG TO REMEMBER")),
        NameResult::TooShort => Some(("rename.error.too_short", "OOPS! YOUR NAME'S TOO SHORT TO PRONOUNCE.")),
        NameResult::NotValid => Some(("rename.error.words", "OOPS! THINK HARDER - THAT'S NOT A VERY NICE NAME.")),
        NameResult::InUse | NameResult::ChangeNotAllowed => Some(("rename.error.taken", "OOPS! SOMEONE'S ALREADY USING THAT NAME.")),
        NameResult::Ok | NameResult::Required | NameResult::MergeHotelDown | NameResult::Other(_) => None,
    }
}

pub fn complain(state: &State, result: NameResult) -> Option<String> {
    complaint(result).map(|(key, fallback)| ink::text(state, key, fallback))
}

impl NameDialog {
    pub fn new(state: &State) -> Self {
        let prompt = ink::text(state, "name", "Enter name here");
        let tips = [
            ink::text(state, "onboarding.characters.tip", "TIP: There are tons of Habbos created every day"),
            ink::text(state, "onboarding.creative.tip", "be creative! You can also use these special characters"),
        ];
        Self::with(Texts { prompt, tips })
    }

    fn with(texts: Texts) -> Self {
        Self {
            text: texts.prompt.clone(),
            texts,
            touched: false,
            verdict: Verdict::Accepted,
            error: None,
            field_error: false,
            waiting: false,
            tips: false,
            idle: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn chosen(&self) -> Option<&str> {
        Some(self.text()).filter(|text| self.touched && !text.is_empty())
    }

    pub fn focus(&mut self) {
        if !std::mem::replace(&mut self.touched, true) && self.text == self.texts.prompt {
            self.text.clear();
            self.changed();
        }
    }

    pub fn typed(&mut self, text: &str) {
        if self.text != text {
            text.clone_into(&mut self.text);
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.idle = Some(IDLE_SECONDS);
        self.forget_verdict();
    }

    fn forget_verdict(&mut self) {
        if self.error.take().is_some() {
            self.field_error = false;
        }
        self.verdict = Verdict::Unknown;
    }

    pub fn advance(&mut self, dt: f32) -> Option<&str> {
        let left = self.idle.as_mut()?;
        *left -= dt;
        if *left > 0.0 {
            return None;
        }
        self.idle = None;
        if self.text.is_empty() {
            return None;
        }
        self.waiting = true;
        Some(&self.text)
    }

    pub fn judged(&mut self, error: Option<String>) {
        self.verdict = Verdict::Accepted;
        if error.is_some() {
            self.field_error = true;
            self.forget_verdict();
            self.verdict = Verdict::Refused;
            self.error = error;
        }
        self.tips = self.verdict != Verdict::Accepted;
    }

    pub fn checked(&mut self, name: &str, error: Option<String>) -> bool {
        if self.text != name {
            return false;
        }
        self.waiting = false;
        self.judged(error);
        true
    }

    fn draw_field(&self, out: &mut DrawList, cache: &mut TextCache, (x, y): (f32, f32), focused: bool) {
        let height = ink::field_height(cache, TEXT_STYLE);
        let area = (x + TEXT_INSET, y + ((FIELD_HEIGHT - height) / 2.0).trunc(), FIELD_WIDTH - TEXT_MARGIN, height);
        let start = out.quads.len();
        if focused {
            draw_edited_line(cache, out, TEXT_STYLE, area, &self.text);
        } else {
            ink::line(cache, out, TEXT_STYLE, &self.text, (area.0, area.1));
        }
        let clip = Clip::Rect { x: area.0, y: area.1, w: area.2, h: area.3 };
        out.quads[start..].iter_mut().for_each(|quad| quad.clip = clip);
    }

    fn draw_tips(&self, out: &mut DrawList, cache: &mut TextCache, balloon: Option<TexRect>, (x, y): (f32, f32)) {
        let start = out.quads.len();
        if let Some(tex) = balloon {
            TIPS_SLICES.draw(out, tex, x, y + TIPS_TOP + TIPS_ARROW, TIPS_SIZE.0, TIPS_SIZE.1);
        }
        out.quads[start..].iter_mut().for_each(|quad| *quad = quad.tint(TIPS_COLOR, u8::MAX));
        let [first, second] = &self.texts.tips;
        let heights: f32 = [first, second].into_iter().map(|tip| ink::wrapped_height(cache, TIPS_STYLE, tip, TIPS_FIRST_WIDTH)).sum();
        let top = y + TIPS_TOP + (TIPS_SIZE.1 + TIPS_ARROW - heights) / 2.0;
        let next = top + ink::wrapped_height(cache, TIPS_STYLE, first, TIPS_WIDTH) + TIPS_GAP;
        ink::wrapped(cache, out, TIPS_STYLE, first, (x + TEXT_INSET, top), TIPS_WIDTH);
        ink::wrapped(cache, out, TIPS_STYLE, second, (x + TEXT_INSET, next), TIPS_WIDTH);
    }

    fn draw_error(out: &mut DrawList, cache: &mut TextCache, backing: Option<TexRect>, error: &str, (x, y): (f32, f32)) {
        let width = FIELD_WIDTH.max(ink::field_width(cache, ERROR_STYLE, error) + ERROR_PADDING);
        if let Some(tex) = backing {
            ERROR_SLICES.draw(out, tex, x, y + ERROR_TOP, width, ERROR_HEIGHT);
        }
        let text_top = ((ERROR_HEIGHT - ink::field_height(cache, ERROR_STYLE)) / 2.0).trunc();
        ink::line(cache, out, ERROR_STYLE, error, (x + TEXT_INSET, y + ERROR_TOP + text_top));
    }

    pub fn draw(&self, out: &mut DrawList, cache: &mut TextCache, assets: &AssetStore, at: (f32, f32), look: Appearance) {
        let backing = if self.field_error { FIELD_ERROR } else { FIELD };
        if let Some(tex) = backing.texture(assets) {
            FIELD_SLICES.draw(out, tex, at.0, at.1, FIELD_WIDTH, FIELD_HEIGHT);
        }
        if self.tips {
            self.draw_tips(out, cache, BALLOON.texture(assets), at);
        }
        self.draw_field(out, cache, at, look.focused);
        let icon = match self.verdict {
            Verdict::Accepted => NAME_OK.texture(assets),
            Verdict::Refused => NAME_ALERT.texture(assets),
            Verdict::Unknown => None,
        };
        if let Some(tex) = icon {
            let (width, height) = (f32::from(tex.w), f32::from(tex.h));
            let spot = (at.0 + FIELD_WIDTH - width - ICON_MARGIN, at.1 + ((FIELD_HEIGHT - height) / 2.0).trunc());
            ink::picture(out, Some(tex), spot, u8::MAX);
        }
        if self.waiting {
            let icon_half = NAME_OK.texture(assets).map_or(0.0, |tex| f32::from(tex.w / 2));
            let center = (at.0 + FIELD_WIDTH - icon_half - ICON_MARGIN, at.1 + (FIELD_HEIGHT / 2.0).trunc() + 2.0);
            draw_wait(out, look.white, center, look.now);
        }
        if let Some(error) = &self.error {
            Self::draw_error(out, cache, ALERT_BOX.texture(assets), error, at);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Appearance {
    pub white: TexRect,
    pub focused: bool,
    pub now: f64,
}

fn draw_wait(out: &mut DrawList, white: TexRect, (x, y): (f32, f32), now: f64) {
    for dot in 0..DOTS {
        let share = dot as f32 / DOTS as f32;
        let (sin, cos) = (share * std::f32::consts::TAU).sin_cos();
        let (left, top) = (x + (DOT_RADIUS * sin).trunc() - 3.0, y + (DOT_RADIUS * cos).trunc() - 3.0);
        let light = (f64::from(share) - now).rem_euclid(1.0);
        for (dx, dy, width, height) in DOT_ROWS {
            let quad = Quad::sprite(white, left + dx, top + dy, false).scaled(width, height);
            out.push(quad.tint(WHITE, (light * 255.0).round() as u8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog() -> NameDialog {
        NameDialog::with(Texts { prompt: "Name".into(), tips: Default::default() })
    }

    #[test]
    fn the_prompt_clears_once_and_is_never_a_name() {
        let mut dialog = dialog();
        assert_eq!((dialog.text(), dialog.chosen()), ("Name", None));
        dialog.focus();
        assert_eq!((dialog.text(), dialog.chosen()), ("", None));
        assert_eq!(dialog.advance(1.0), None);
        dialog.typed("Name");
        dialog.focus();
        assert_eq!((dialog.text(), dialog.chosen()), ("Name", Some("Name")));
    }

    #[test]
    fn a_name_is_checked_half_a_second_after_the_last_key() {
        let mut dialog = dialog();
        dialog.focus();
        dialog.typed("Al");
        assert_eq!(dialog.advance(0.4), None);
        dialog.typed("Ali");
        assert_eq!(dialog.advance(0.4), None);
        assert_eq!(dialog.advance(0.2), Some("Ali"));
        assert!(dialog.waiting);
        assert_eq!(dialog.advance(1.0), None);
        assert!(!dialog.checked("Al", None) && dialog.waiting);
        assert!(dialog.checked("Ali", None) && !dialog.waiting && !dialog.tips);
    }

    #[test]
    fn a_refused_name_shows_its_error_and_the_tips_until_it_changes() {
        let mut dialog = dialog();
        dialog.focus();
        dialog.typed("Bad");
        assert!(dialog.checked("Bad", Some("Taken".into())));
        assert_eq!(
            (dialog.verdict, dialog.error.as_deref(), dialog.field_error, dialog.tips),
            (Verdict::Refused, Some("Taken"), true, true)
        );
        dialog.typed("Good");
        assert_eq!((dialog.verdict, &dialog.error, dialog.field_error, dialog.tips), (Verdict::Unknown, &None, false, true));
        assert!(dialog.checked("Good", None) && !dialog.tips);
        assert!(complaint(NameResult::InUse).is_some() && complaint(NameResult::Ok).is_none());
    }
}
