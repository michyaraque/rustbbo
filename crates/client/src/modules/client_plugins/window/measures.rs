use plugins::ui::{Kind, TextLook, Widget};

use super::letters::Ground;
use super::pictures::{ICON, avatar_size};
use super::style::{BUTTON_PADDING, GAP, ROW_PADDING};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::{text_width, text_within};

const LEAST_SHARE: i32 = 150;
pub const LEAST_LABEL: i32 = 70;
pub const MENU_WIDTH: i32 = 166;
pub const SLIDER_WIDTH: i32 = 140 + 44 + GAP;

/// What has to be known from outside to give each widget its room.
pub struct Measures<'a> {
    pub ui: &'a UiContent,
    pub text: &'a mut TextCache,
    pub picture: &'a dyn Fn(&str) -> Option<(i32, i32)>,
    pub view: &'a dyn Fn(u32) -> Option<(i32, i32)>,
    /// Whether what is drawn now is clicked as a part of what is around it.
    pub is_part: bool,
    pub ground: Ground,
}

/// Whether a widget fills the line where it is, instead of taking only what it needs.
pub fn is_flexible(kind: &Kind) -> bool {
    !matches!(
        kind,
        Kind::Button { .. }
            | Kind::Link(_)
            | Kind::Image(_)
            | Kind::Avatar { .. }
            | Kind::Furni { .. }
            | Kind::Badge { .. }
            | Kind::Space(_)
    )
}

impl Measures<'_> {
    pub fn width_of(&mut self, text: &str, size: &str, is_bold: bool) -> i32 {
        text_width(self.ui, self.text, &self.ground.words(text, size, is_bold))
    }

    pub fn button_width(&mut self, label: &str) -> i32 {
        text_width(self.ui, self.text, &Ground::Window.words(label, "13", true)) + BUTTON_PADDING
    }

    fn text_room(&mut self, text: &str, look: &TextLook) -> i32 {
        text.lines().map(|line| self.width_of(line, if look.is_small { "11" } else { "12" }, look.is_bold) + 6).max().unwrap_or_default()
    }

    /// The widest word of a text: with less room it would be cut.
    fn word_room(&mut self, text: &str, look: &TextLook) -> i32 {
        text.split_whitespace().map(|word| self.text_room(word, look)).max().unwrap_or_default()
    }

    /// The least room a widget can have.
    pub fn least(&mut self, widget: &Widget) -> i32 {
        match &widget.kind {
            Kind::Button { label, .. } => self.button_width(label),
            Kind::Link(label) => self.width_of(label, "12", false) + 6,
            Kind::Text { text, look } => self.word_room(text, look).min(LEAST_SHARE),
            Kind::Title(_) | Kind::Separator | Kind::Progress { .. } => LEAST_SHARE / 2,
            Kind::Space(pixels) => *pixels as i32,
            Kind::Image(image) => (self.picture)(image.file()).unwrap_or_default().0,
            Kind::Avatar { is_head, .. } => avatar_size(*is_head).0,
            Kind::Furni { .. } | Kind::Badge { .. } => ICON,
            Kind::Column(inside) => inside.iter().map(|widget| self.least(widget)).max().unwrap_or_default(),
            Kind::Slider { .. } => SLIDER_WIDTH + LEAST_LABEL + ROW_PADDING,
            Kind::Choice { .. } => MENU_WIDTH + LEAST_LABEL + ROW_PADDING,
            _ => LEAST_SHARE,
        }
    }

    /// A title cut to its room.
    pub fn shortened(&mut self, label: &str, size: &str, width: i32) -> String {
        let words = Ground::Window.words(label, size, true);
        if text_width(self.ui, self.text, &words) <= width {
            return label.to_owned();
        }
        text_within(self.ui, self.text, &words, width)
    }

    /// The room a widget takes in a row when there is enough, or nothing when it fills whatever there is.
    pub fn wanted(&mut self, widget: &Widget) -> Option<i32> {
        match &widget.kind {
            Kind::Text { text, look } => Some(self.text_room(text, look)),
            Kind::Column(inside) | Kind::Row(inside) if inside.is_empty() => Some(0),
            Kind::Column(inside) => inside.iter().try_fold(0, |most, widget| Some(self.wanted(widget)?.max(most))),
            Kind::Row(inside) => {
                let gaps = GAP * (inside.len() as i32 - 1);
                inside.iter().try_fold(gaps, |sum, widget| Some(sum + self.wanted(widget)?))
            }
            kind if is_flexible(kind) => None,
            _ => Some(self.least(widget)),
        }
    }
}
