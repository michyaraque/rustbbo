use render::{DrawList, Quad, TexRect};

use super::button::{self, Button};
use super::card;
use super::environment::Environments;
use super::localization::Localization;
use super::prelude::{FLAGS, GREEN, LOGO, SELECTED_FLAG};
use super::view::{PADDING, SCREEN_MARGIN, THICK, TITLE_STYLE, snap};
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};

const PER_ROW: usize = 9;
const THUMB: f32 = 80.0;
const SPACING: f32 = 5.0;
const LOGO_GAP: f32 = 16.0;
const FLAGS_GAP: f32 = 28.0;
const BOTTOM_GAP: f32 = 28.0;
const TITLE: &str = "connection.login.environment.choose";
const USE_TICKET: &str = "connection.login.useTicket";
const NAME_STYLE: Style = Style::new(FontFace::Ubuntu, 20, 0xFFFFFF).with_antialias(THICK);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Choose(usize),
    UseTicket,
}

#[derive(Default, Clone, Copy)]
struct Layout {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    title: f32,
    flags: f32,
    footer: f32,
    per_row: usize,
}

pub struct EnvironmentView {
    use_ticket: Button,
    pressed: Option<usize>,
    layout: Layout,
}

fn columns(screen_width: f32) -> usize {
    let room = screen_width - 2.0 * (SCREEN_MARGIN + PADDING) + SPACING;
    ((room / (THUMB + SPACING)) as usize).clamp(1, PER_ROW)
}

fn cell(index: usize, per_row: usize) -> (f32, f32) {
    ((index % per_row) as f32 * (THUMB + SPACING), (index / per_row) as f32 * (THUMB + SPACING))
}

impl Default for EnvironmentView {
    fn default() -> Self {
        Self { use_ticket: Button::enabled(PADDING), pressed: None, layout: Layout::default() }
    }
}

impl EnvironmentView {
    fn local(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x - self.layout.x, y - self.layout.y)
    }

    fn flag_at(&self, point: (f32, f32)) -> Option<usize> {
        let (x, y) = self.local(point);
        (0..FLAGS.len()).filter(|_| self.layout.per_row > 0).find(|&index| {
            let (left, top) = cell(index, self.layout.per_row);
            let (left, top) = (left + PADDING, top + self.layout.flags);
            (left..left + THUMB).contains(&x) && (top..top + THUMB).contains(&y)
        })
    }

    pub fn bottom(&self) -> f32 {
        self.layout.y + self.layout.height
    }

    pub fn hover(&mut self, point: (f32, f32)) {
        self.use_ticket.hover(self.local(point), self.layout.footer);
    }

    pub fn press(&mut self, point: (f32, f32)) {
        self.use_ticket.press(self.local(point), self.layout.footer);
        self.pressed = self.flag_at(point);
    }

    pub fn release(&mut self, point: (f32, f32)) -> Option<Action> {
        let pressed = self.pressed.take();
        if self.use_ticket.release(self.local(point), self.layout.footer) {
            return Some(Action::UseTicket);
        }
        pressed.filter(|&index| self.flag_at(point) == Some(index)).map(Action::Choose)
    }

    fn arrange(&mut self, text: &mut TextCache, caption: &str, logo: Option<TexRect>, (w, h): (u32, u32)) {
        let (w, h) = (w as f32, h as f32);
        let per_row = columns(w);
        let rows = FLAGS.len().div_ceil(per_row) as f32;
        let width = per_row as f32 * (THUMB + SPACING) - SPACING + 2.0 * PADDING;
        let title = PADDING + logo.map_or(0.0, |t| f32::from(t.h)) + LOGO_GAP;
        let flags = title + text.line_height(TITLE_STYLE) + FLAGS_GAP;
        let footer = flags + rows * (THUMB + SPACING) - SPACING + BOTTOM_GAP;
        let height = footer + button::HEIGHT + PADDING;
        let x = snap(((w - width) / 2.0).max(SCREEN_MARGIN));
        let y = card::top(h, height);
        self.layout = Layout { x, y, width, height, title, flags, footer, per_row };
        self.use_ticket.w = button::natural_width(text, caption);
        self.use_ticket.x = width - PADDING - self.use_ticket.w;
    }

    pub fn draw(
        &mut self,
        out: &mut DrawList,
        (text, assets, white): (&mut TextCache, &AssetStore, TexRect),
        screen: (u32, u32),
        localization: &Localization,
        environments: &Environments,
    ) {
        if !text.is_ready(FontFace::Ubuntu) || !text.is_ready(FontFace::UbuntuBold) {
            return;
        }
        let logo = assets.peek_image(LOGO.key);
        let caption = localization.text(USE_TICKET);
        self.arrange(text, &caption, logo, screen);
        let l = self.layout;
        card::draw(out, white, (l.x, l.y, l.width, l.height));
        if let Some(tex) = logo {
            out.push(Quad::sprite(tex, snap(l.x + (l.width - f32::from(tex.w)) / 2.0), l.y + PADDING, false));
        }
        let title = localization.text(TITLE);
        let title_x = snap(l.x + (l.width - text.width(TITLE_STYLE, &title)) / 2.0);
        text.draw(out, TITLE_STYLE, title_x, l.y + l.title, &title);
        self.draw_flags(out, assets, environments.selected_index());
        if let Some(environment) = environments.selected() {
            let y = snap(l.y + l.footer + (button::HEIGHT - text.line_height(NAME_STYLE)) / 2.0);
            text.draw(out, NAME_STYLE, l.x + PADDING, y, &environment.name);
        }
        self.use_ticket.draw(out, (text, assets), &GREEN, (l.x, l.y + l.footer), &caption);
    }

    fn draw_flags(&self, out: &mut DrawList, assets: &AssetStore, selected: usize) {
        let l = self.layout;
        let place = |index: usize| {
            let (x, y) = cell(index, l.per_row);
            (l.x + PADDING + x, l.y + l.flags + y)
        };
        let chosen = FLAGS.get(selected).and_then(|flag| assets.peek_image(flag.key));
        if let (Some(marker), Some(flag)) = (assets.peek_image(SELECTED_FLAG.key), chosen) {
            let (x, y) = place(selected);
            let beside = |outer: u16, inner: u16| (f32::from(outer) - f32::from(inner)) / 2.0 + 1.0;
            out.push(Quad::sprite(marker, snap(x - beside(marker.w, flag.w)), snap(y - beside(marker.h, flag.h)), false));
        }
        for (index, flag) in FLAGS.iter().enumerate() {
            if let Some(tex) = assets.peek_image(flag.key) {
                let (x, y) = place(index);
                out.push(Quad::sprite(tex, x, y, false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_fill_rows_of_nine_and_fewer_on_narrow_screens() {
        assert_eq!((columns(1100.0), columns(360.0), columns(10.0)), (9, 3, 1));
        assert_eq!((cell(8, 9), cell(9, 9)), ((680.0, 0.0), (0.0, 85.0)));
    }

    #[test]
    fn a_flag_is_chosen_when_pressed_and_released_on_it() {
        let mut view = EnvironmentView { layout: Layout { per_row: 9, footer: 400.0, ..Layout::default() }, ..EnvironmentView::default() };
        let second = (PADDING + THUMB + SPACING + 1.0, 1.0);
        view.press(second);
        assert_eq!(view.release(second), Some(Action::Choose(1)));
        view.press(second);
        assert_eq!(view.release((PADDING, 1.0)), None);
        view.use_ticket.w = 50.0;
        view.press((PADDING + 1.0, 410.0));
        assert_eq!(view.release((PADDING + 1.0, 410.0)), Some(Action::UseTicket));
    }
}
