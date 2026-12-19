use assets::gamedata::Variables;
use proto::messages::WiredUiConfiguration;
use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::engine::text::TextCache;

const ROWS: usize = 5;
pub const PAGE_SIZE: usize = 4;
const OPTION_SPACING: i32 = 6;
const MIN_ROW_HEIGHT: i32 = 42;
const LABEL_MARGIN: i32 = 32;
const LABEL_PADDING: i32 = 20;
const MAX_WIDTH: i32 = 520;
const SCREEN_MARGIN: i32 = 32;
const TITLE_MARGIN: i32 = 48;
const BOTTOM_MARGIN: i32 = 18;
const DIVIDER_ABOVE: i32 = 10;
const SCROLLBAR: i32 = 12;
const MIN_BOTTOM_SPACE: i32 = 80;
const BOTTOM_GAP: i32 = 12;
const PAGE_BUTTON_MAX: i32 = 132;
const TEMPLATE: &str = "option_template";
const ROW_PREFIX: &str = "cutscene_option_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Option(usize),
    Previous,
    Next,
}

pub fn page_count(options: usize) -> usize {
    options.div_ceil(PAGE_SIZE).max(1)
}

pub fn shown_on_page(options: usize, page: usize) -> (usize, usize) {
    if options > ROWS {
        let first = page * PAGE_SIZE;
        (first, PAGE_SIZE.min(options.saturating_sub(first)))
    } else {
        (0, options)
    }
}

pub struct Cutscene {
    pub window: Window,
    pub data: WiredUiConfiguration,
    pub page: usize,
    template: Node,
}

impl Cutscene {
    pub fn new(ui: &UiContent) -> Self {
        let mut root = ui.wired_ui.cutscene.root.clone();
        let template = root.take(TEMPLATE).unwrap_or_default();
        if let Some(options) = root.find_mut("options") {
            options.children = (0..ROWS)
                .map(|i| {
                    let mut row = template.clone();
                    row.name = format!("{ROW_PREFIX}{i}").into();
                    row.visible = true;
                    row
                })
                .collect();
        }
        let mut window = Window::new(root).in_context(Context::Widgets);
        window.visible = false;
        Self { window, data: WiredUiConfiguration::default(), page: 0, template }
    }

    pub fn show(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, data: WiredUiConfiguration, screen: (i32, i32)) {
        self.data = data;
        self.page = 0;
        self.layout(ui, texts, cache, screen);
        self.window.visible = true;
    }

    pub fn layout(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, screen: (i32, i32)) {
        let top = BOTTOM_GAP;
        let bottom = screen.1 - MIN_BOTTOM_SPACE.max(top);
        let width = MAX_WIDTH.min(screen.0 - SCREEN_MARGIN);
        self.render(ui, texts, cache, width, bottom - top);
        let (w, h) = (self.window.root.rect.w, self.window.root.rect.h);
        self.window.origin = ((screen.0 - w) / 2, 8.max(bottom - h));
    }

    fn row_height(ui: &UiContent, cache: &mut TextCache, row: &mut Node, label: &str, width: i32) -> i32 {
        row.rect.w = width;
        if let Some(l) = row.find_mut("label") {
            l.caption = label.to_string();
            l.rect.w = width - LABEL_MARGIN;
        }
        let h = row.find("label").map_or(0, |l| crate::windows::text_height(ui, cache, l)) + 4;
        let height = MIN_ROW_HEIGHT.max(h + LABEL_PADDING);
        if let Some(l) = row.find_mut("label") {
            l.rect.h = h;
            l.rect.y = (height - h) / 2;
        }
        row.rect.h = height;
        height
    }

    fn rows(&mut self, ui: &UiContent, cache: &mut TextCache, width: i32, first: usize, count: usize) -> i32 {
        let mut total = 0;
        let data = &self.data;
        let Some(options) = self.window.root.find_mut("options") else { return 0 };
        let mut y = 0;
        for (i, row) in options.children.iter_mut().enumerate() {
            row.visible = i < count;
            if !row.visible {
                continue;
            }
            let label = data.options.get(first + i).map_or("", |o| o.text.as_str());
            let h = Self::row_height(ui, cache, row, label, width);
            row.rect.y = y;
            y += h + OPTION_SPACING;
            total += h + if i == 0 { 0 } else { OPTION_SPACING };
        }
        total
    }

    fn render(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, width: i32, height: i32) {
        let title = if self.data.title.is_empty() { texts.get("wired.ui.cutscene.default_title").unwrap_or_default() } else { self.data.title.clone() };
        self.window.caption("title", title);
        let title_bottom = {
            let Some(t) = self.window.root.find_mut("title") else { return };
            t.rect.w = width - TITLE_MARGIN;
            let h = crate::windows::text_height(ui, cache, t) + 6;
            t.rect.h = h;
            t.rect.y + h
        };
        let options_y = title_bottom + BOTTOM_MARGIN;
        let options_w = width - SCREEN_MARGIN;
        let paged = self.data.options.len() > ROWS;
        let pagination_h = if paged { self.window.root.find("pagination").map_or(0, |p| p.rect.h) + OPTION_SPACING } else { 0 };
        let max_h = MIN_ROW_HEIGHT.max(height - options_y - pagination_h - BOTTOM_MARGIN);
        let (first, count) = shown_on_page(self.data.options.len(), self.page);
        let mut used = self.rows(ui, cache, options_w, first, count);
        if used > max_h {
            used = self.rows(ui, cache, options_w - SCROLLBAR, first, count);
        }
        if paged && count < PAGE_SIZE {
            let mut filler = self.template.clone();
            let h = Self::row_height(ui, cache, &mut filler, " ", options_w);
            used += (PAGE_SIZE - count) as i32 * (h + OPTION_SPACING);
        }
        let options_h = max_h.min(used);
        let root = &mut self.window.root;
        if let Some(o) = root.find_mut("options") {
            o.rect = ui::skin::Rect::new(o.rect.x, options_y, options_w, options_h);
        }
        if let Some(d) = root.find_mut("divider") {
            d.rect.y = options_y - DIVIDER_ABOVE;
        }
        let window_h = options_y + options_h + pagination_h + BOTTOM_MARGIN;
        root.resize(width, window_h);
        if let Some(p) = root.find_mut("pagination") {
            p.visible = paged;
            if paged {
                p.rect.w = options_w;
                p.rect.y = options_y + options_h + OPTION_SPACING;
            }
        }
        if paged {
            let pages = page_count(self.data.options.len());
            self.window.caption("page_number", format!("{} / {}", self.page + 1, pages));
            let number_w = self.window.root.find("page_number").map_or(0, |n| crate::windows::text_width(ui, cache, n));
            let side = PAGE_BUTTON_MAX.min(((options_w - number_w) / 2).max(0));
            let (first_page, last_page) = (self.page == 0, self.page + 1 >= pages);
            for (name, x, disabled) in [("previous_page", 0, first_page), ("next_page", options_w - side, last_page)] {
                if let Some(b) = self.window.root.find_mut(name) {
                    b.rect.x = x;
                    let h = b.rect.h;
                    b.resize(side, h);
                    b.state = if disabled { State::Disabled } else { State::Default };
                }
            }
        }
        self.window.arrange();
    }

    pub fn clicked(&self, path: &[String]) -> Option<Click> {
        for p in path.iter().rev() {
            if let Some(i) = p.strip_prefix(ROW_PREFIX).and_then(|i| i.parse::<usize>().ok()) {
                return Some(Click::Option(shown_on_page(self.data.options.len(), self.page).0 + i));
            }
            let disabled = |name: &str| self.window.root.find(name).is_some_and(|n| n.state == State::Disabled);
            match p.as_str() {
                "previous_page" if !disabled("previous_page") => return Some(Click::Previous),
                "next_page" if !disabled("next_page") => return Some(Click::Next),
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_page_by_four_only_beyond_five() {
        assert_eq!(shown_on_page(5, 0), (0, 5));
        assert_eq!(shown_on_page(6, 0), (0, 4));
        assert_eq!(shown_on_page(6, 1), (4, 2));
        assert_eq!((page_count(6), page_count(9), page_count(0)), (2, 3, 1));
    }
}
