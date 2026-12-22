use crate::content::localization::Params;
use ui::layout::Node;
use ui::window::Window;

use crate::windows::table::{Column, Table, TableRow};
use super::{disable, set_caption, set_visible};
use crate::content::UiContent;
use crate::engine::text::TextCache;

const REQUEST_SAME_PAGE_TIMEOUT_MS: f64 = 2000.0;
const LOADING_ICON: &str = "searching_icon";
const TABLE_CONTAINER: &str = "table_view";
pub const PAGE_INPUT: &str = "pagina_number_input";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    First,
    Previous,
    Next,
    Last,
    Refresh,
    Close,
    PageInput,
}

impl Nav {
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "first_page_btn" => Self::First,
            "prev_page_btn" => Self::Previous,
            "next_page_btn" => Self::Next,
            "last_page_btn" => Self::Last,
            "refresh_btn" => Self::Refresh,
            "header_button_close" => Self::Close,
            PAGE_INPUT => Self::PageInput,
            _ => return None,
        })
    }
}

pub fn last_page(total_entries: i32, page_size: i32) -> i32 {
    (total_entries - 1).max(0) / page_size + 1
}

pub struct PagedWindow<R> {
    pub window: Window,
    pub table: Table<R>,
    shown: bool,
    pending_page: i32,
    last_request: f64,
    same_page_timeout: bool,
    rendered: (i32, i32),
    pub relayout: bool,
}

impl<R: TableRow> PagedWindow<R> {
    pub fn new(layout: &Node, table: &Node, prefix: &'static str, columns: Vec<Column>, same_page_timeout: bool) -> Self {
        let mut window = Window::new(layout.clone());
        window.visible = false;
        Self {
            window,
            table: Table::new(table, prefix, columns, true, true),
            shown: false,
            pending_page: -1,
            last_request: f64::NEG_INFINITY,
            same_page_timeout,
            rendered: (0, 0),
            relayout: true,
        }
    }

    pub fn is_showing(&self) -> bool {
        self.shown
    }

    pub fn show(&mut self, screen: (i32, i32)) {
        if self.shown {
            return;
        }
        self.shown = true;
        self.window.visible = true;
        self.window.center(screen);
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.window.visible = false;
    }

    pub fn can_request(&self, same_page: bool, now: f64, ratelimit: f64) -> bool {
        !(self.last_request > now - ratelimit
            || (self.same_page_timeout && same_page && self.last_request > now - REQUEST_SAME_PAGE_TIMEOUT_MS))
    }

    pub fn request_page(&mut self, page: i32, now: f64, ratelimit: f64) -> bool {
        if !self.can_request(page == self.pending_page, now, ratelimit) {
            return false;
        }
        self.pending_page = page;
        self.last_request = now;
        true
    }

    pub fn loading(&mut self, on: bool) {
        set_visible(&mut self.window.root, LOADING_ICON, on);
    }

    pub fn page_loaded(&mut self, current: i32, last: i32, total: i32, paging_text: &str) {
        self.page_loaded_with(current, last, total, paging_text, "entries_count");
    }

    pub fn page_loaded_with(&mut self, current: i32, last: i32, total: i32, paging_text: &str, count_token: &str) {
        self.loading(false);
        if current == self.pending_page {
            self.pending_page = -1;
        }
        let root = &mut self.window.root;
        disable(root, "first_page_btn", current <= 1);
        disable(root, "prev_page_btn", current <= 1);
        disable(root, "next_page_btn", current >= last);
        disable(root, "last_page_btn", current >= last);
        let parts: Vec<&str> = paging_text.split("%page%").collect();
        if let [start, end] = parts[..] {
            set_caption(root, "pagina_text_start", start.fill_param(count_token, &total.to_string()));
            set_caption(root, "pagina_text_end", end.fill_param("page_count", &last.to_string()));
            set_caption(root, PAGE_INPUT, current.to_string());
        }
        self.relayout = true;
    }

    pub fn input_page(text: &str, current: i32, last: i32) -> (i32, Option<i32>) {
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        let mut page = digits.parse::<i64>().map_or(0, |n| n as i32);
        if page < 1 {
            page = 1;
        } else if page > last {
            page = last;
        }
        (page, (current != -1 && page != current).then_some(page))
    }

    pub fn draw_tables(&mut self, ui: &UiContent, text: &mut TextCache, now: f64) {
        let Some(container) = self.window.root.find(TABLE_CONTAINER) else { return };
        let size = (container.rect.w, container.rect.h);
        let snapshot = container.clone();
        self.table.sync_scroll(&snapshot);
        self.table.animate(now);
        if !self.table.is_dirty() && size == self.rendered {
            return;
        }
        if let Some(target) = self.window.root.find_mut(TABLE_CONTAINER) {
            self.table.render(target, now, |n: &Node| crate::windows::text_width(ui, text, n));
            self.rendered = size;
            self.relayout = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_page_counts_partial_pages() {
        assert_eq!(last_page(0, 50), 1);
        assert_eq!(last_page(50, 50), 1);
        assert_eq!(last_page(51, 50), 2);
    }

    #[test]
    fn typed_pages_clamp_to_the_range() {
        assert_eq!(PagedWindow::<NoRow>::input_page("0", 2, 5), (1, Some(1)));
        assert_eq!(PagedWindow::<NoRow>::input_page("9", 2, 5), (5, Some(5)));
        assert_eq!(PagedWindow::<NoRow>::input_page("2", 2, 5), (2, None));
    }

    struct NoRow;

    impl TableRow for NoRow {
        fn id(&self) -> String {
            String::new()
        }
        fn cell(&self, _: usize) -> crate::windows::table::Cell {
            crate::windows::table::Cell::text("")
        }
        fn updated(&self, _: usize, _: &Self) -> bool {
            false
        }
    }
}
