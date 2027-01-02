use std::collections::BTreeMap;

use plugins::ui::{Kind, Scrollbar, Style, TextLook, Widget};

use super::accent::Accent;
use super::coat::Coat;
use super::letters::Ground;
use super::paints::Paints;
use super::markup::{PEN, QUIET_EDGES};
use super::avatars::sized_avatar;
use super::pictures::{FACE, FURNI_VIEW, ICON, avatar_size};
use super::slot::{SLOT, SLOT_GAP};
use super::style::{BUTTON_PADDING, GAP, ROW_PADDING, WHOLE_PADDING};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::{text_width, text_within};

const LEAST_SHARE: i32 = 150;
const LEAST_NUMBER: i32 = 36;
const MOST_SHORT: u32 = 24;
const LETTER: i32 = 6;
pub const ARROWS_WIDTH: i32 = 14;
pub const LEAST_LABEL: i32 = 70;
pub const SWITCH_WIDTH: i32 = 38;
pub const MENU_WIDTH: i32 = 166;
pub const SLIDER_WIDTH: i32 = 140 + 44 + GAP;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageShape {
    pub size: (i32, i32),
    pub is_wide: bool,
    pub is_high: bool,
}

pub struct Measures<'a> {
    pub ui: &'a UiContent,
    pub text: &'a mut TextCache,
    pub picture: &'a dyn Fn(&str) -> Option<(i32, i32)>,
    pub view: &'a dyn Fn(u32) -> Option<PageShape>,
    pub is_part: bool,
    pub is_bare: bool,
    pub is_in_card: bool,
    pub held: Vec<u32>,
    pub ground: Ground,
    pub coat: Coat,
    pub accent: Accent,
    pub bar: Scrollbar,
    pub paints: Paints,
    pub styles: &'a BTreeMap<u32, Style>,
    pub tab_style: Option<&'a Style>,
    pub room_below: i32,
}

pub fn is_flexible(kind: &Kind) -> bool {
    !matches!(
        kind,
        Kind::Button { .. }
            | Kind::DressedButton { .. }
            | Kind::Link(_)
            | Kind::Image(_)
            | Kind::Avatar { .. }
            | Kind::PosedAvatar { .. }
            | Kind::Face { .. }
            | Kind::Furni { .. }
            | Kind::FurniView { .. }
            | Kind::Badge { .. }
            | Kind::Slot(_)
            | Kind::Canvas(_)
            | Kind::Space(_)
    ) && !matches!(kind, Kind::Box { look, .. } if look.width.is_some())
}

impl Measures<'_> {
    pub fn is_bare_switch(&self, kind: &Kind) -> bool {
        self.is_in_card && matches!(kind, Kind::Toggle { label, .. } if label.is_empty())
    }

    pub fn width_of(&mut self, text: &str, size: &str, is_bold: bool) -> i32 {
        text_width(self.ui, self.text, &self.ground.words(text, size, is_bold))
    }

    pub fn button_width(&mut self, label: &str) -> i32 {
        text_width(self.ui, self.text, &Ground::Window.words(label, "13", true)) + BUTTON_PADDING
    }

    fn text_room(&mut self, text: &str, look: &TextLook) -> i32 {
        text.lines().map(|line| self.width_of(line, if look.is_small { "11" } else { "12" }, look.is_bold) + 6).max().unwrap_or_default()
    }

    fn word_room(&mut self, text: &str, look: &TextLook) -> i32 {
        text.split_whitespace().map(|word| self.text_room(word, look)).max().unwrap_or_default()
    }

    pub fn least(&mut self, widget: &Widget) -> i32 {
        match &widget.kind {
            Kind::Button { label, .. } => self.button_width(label),
            Kind::DressedButton { label, look, .. } => self.dressed_width(label, look),
            kind if self.is_bare_switch(kind) => SWITCH_WIDTH,
            Kind::Segments { label, options, .. } if label.is_empty() => self.segments_width(options),
            Kind::Noted { inside, .. } | Kind::Barred { inside, .. } => inside.iter().map(|widget| self.least(widget)).max().unwrap_or_default(),
            Kind::Link(label) => self.width_of(label, "12", false) + 6,
            Kind::Text { text, look } | Kind::ItalicText { text, look } => self.word_room(text, look).min(LEAST_SHARE),
            Kind::Rich(pieces) => self.rich_width(pieces).min(LEAST_SHARE),
            Kind::Title(_) | Kind::Separator | Kind::Progress { .. } => LEAST_SHARE / 2,
            Kind::Space(pixels) => *pixels as i32,
            Kind::RightClick | Kind::Frame(_) | Kind::Accent(_) | Kind::Scrollbar(_) | Kind::TabStyle(_) | Kind::Fade(_) | Kind::Key(_) => 0,
            Kind::Image(image) => (self.picture)(image.file()).unwrap_or_default().0,
            Kind::Avatar { is_head, .. } => avatar_size(*is_head).0,
            Kind::PosedAvatar { size, .. } => sized_avatar(*size).0,
            Kind::Box { look, inside } => look.width.map_or_else(
                || inside.iter().map(|widget| self.least(widget)).max().unwrap_or_default() + 2 * look.padding as i32,
                |width| width as i32,
            ),
            Kind::Face { .. } => FACE.0,
            Kind::Furni { .. } | Kind::Badge { .. } => ICON,
            Kind::FurniView { .. } => FURNI_VIEW.0,
            Kind::Slot(_) => SLOT,
            Kind::Canvas(look) => look.width as i32,
            Kind::Column(inside) | Kind::Popup(inside) => inside.iter().map(|widget| self.least(widget)).max().unwrap_or_default(),
            Kind::Number { label, step, .. } if label.is_empty() => LEAST_NUMBER + if *step > 0.0 { ARROWS_WIDTH } else { 0 },
            Kind::Slider { .. } => SLIDER_WIDTH + LEAST_LABEL + ROW_PADDING,
            Kind::Choice { .. } => MENU_WIDTH + LEAST_LABEL + ROW_PADDING,
            _ => LEAST_SHARE,
        }
    }

    pub fn need_of<'w>(&mut self, cells: impl Iterator<Item = &'w Widget>) -> i32 {
        cells.map(|cell| self.need(cell)).max().unwrap_or_default()
    }

    fn need(&mut self, widget: &Widget) -> i32 {
        match &widget.kind {
            Kind::Row(inside) if !widget.is_whole => {
                let gaps = GAP * (inside.len() as i32 - 1).max(0);
                inside.iter().map(|widget| self.need(widget)).sum::<i32>() + gaps
            }
            Kind::Column(inside) if !widget.is_whole => self.need_of(inside.iter()),
            Kind::Text { .. } | Kind::ItalicText { .. } | Kind::Rich(_) | Kind::Title(_) | Kind::Row(_) | Kind::Column(_) => 0,
            Kind::Number { label, .. } if !label.is_empty() => 0,
            kind if is_flexible(kind) && !matches!(kind, Kind::Number { .. }) => 0,
            _ => self.least(widget),
        }
    }

    pub fn shortened(&mut self, label: &str, size: &str, width: i32) -> String {
        let words = Ground::Window.words(label, size, true);
        if text_width(self.ui, self.text, &words) <= width {
            return label.to_owned();
        }
        text_within(self.ui, self.text, &words, width)
    }

    pub fn wanted(&mut self, widget: &Widget) -> Option<i32> {
        let is_framed = widget.is_whole && !self.is_bare && matches!(widget.kind, Kind::Row(_) | Kind::Column(_));
        let around = if is_framed { WHOLE_PADDING } else { 0 };
        self.wanted_inside(widget).map(|room| room + around)
    }

    pub fn snug(&mut self, widget: &Widget) -> i32 {
        if let Some(room) = self.wanted(widget) {
            return room;
        }
        match &widget.kind {
            Kind::Input { label, value, placeholder, longest: longest @ 1..=MOST_SHORT, lines: 1, .. } if label.is_empty() => {
                let most = *longest as i32 * LETTER;
                let text = if value.is_empty() { placeholder } else { value };
                self.width_of(text, "9", false).min(most) + LETTER + QUIET_EDGES + PEN.0
            }
            Kind::Column(inside) if !widget.is_whole => self.snug_of(inside),
            Kind::List { rows, .. } | Kind::ListFromBottom { rows, .. } | Kind::ListFill { rows, .. } => { self.snug_of(rows) + self.bar_room() }
            Kind::Grid { columns, cells } if !cells.is_empty() => {
                let is_of_slots = cells.iter().all(|cell| matches!(cell.kind, Kind::Slot(_)));
                let columns = (*columns as i32).min(cells.len() as i32);
                self.snug_of(cells) * columns + if is_of_slots { SLOT_GAP } else { GAP } * (columns - 1)
            }
            _ => self.least(widget),
        }
    }

    pub fn snug_of(&mut self, widgets: &[Widget]) -> i32 {
        widgets.iter().map(|widget| self.snug(widget)).max().unwrap_or_default()
    }

    fn wanted_inside(&mut self, widget: &Widget) -> Option<i32> {
        match &widget.kind {
            Kind::Text { text, look } | Kind::ItalicText { text, look } => Some(self.text_room(text, look)),
            Kind::Rich(pieces) => Some(self.rich_width(pieces)),
            Kind::Column(inside) | Kind::Row(inside) if inside.is_empty() => Some(0),
            Kind::Column(inside) => inside.iter().try_fold(0, |most, widget| Some(self.wanted(widget)?.max(most))),
            Kind::Row(inside) => {
                let gaps = GAP * (inside.len() as i32 - 1);
                inside.iter().try_fold(gaps, |sum, widget| Some(sum + self.wanted(widget)?))
            }
            kind if self.is_bare_switch(kind) => Some(SWITCH_WIDTH),
            Kind::Segments { label, options, .. } if label.is_empty() => Some(self.segments_width(options)),
            kind if is_flexible(kind) => None,
            _ => Some(self.least(widget)),
        }
    }
}
