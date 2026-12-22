use proto::messages::{WiredLogEntry, WiredLogPage};
use ui::layout::Node;
use ui::skin::State;

use super::Env;
use super::paged::{Nav, PagedWindow, last_page};
use crate::windows::table::{Align, Cell, Column, TableRow};

pub const PAGE_SIZE: i32 = 50;
const REQUEST_PAGE_RATELIMIT_MS: f64 = 190.0;
const REFRESH_MS: f64 = 2500.0;
const COLORS: [u32; 4] = [4607, 11757568, 14362624, 10158534];
pub const FILTER_INPUT: &str = "filter_input";
pub const SOURCE_MENU: &str = "log_source_menu";
pub const LEVEL_MENU: &str = "log_level_menu";
const AUTO_REFRESH: &str = "auto_refresh_cbx";

pub struct LogRow {
    entry: WiredLogEntry,
    source: String,
    level: String,
}

impl TableRow for LogRow {
    fn id(&self) -> String {
        self.entry.id.to_string()
    }

    fn cell(&self, column: usize) -> Cell {
        let color = usize::try_from(self.entry.level).ok().and_then(|l| COLORS.get(l)).copied().unwrap_or(COLORS[0]);
        let cell = match column {
            0 => Cell::text(self.entry.timestamp_text.clone()).inspectable(false, None),
            1 => Cell::text(self.source.clone()),
            2 => Cell::text(self.level.clone()),
            3 => Cell::text(self.entry.message.clone()).inspectable(false, None),
            _ => Cell::text(""),
        };
        Cell { color, ..cell }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

pub fn request(env: &mut Env, page: i32, level: i32, source: i32, query: &str) {
    env.send("WiredGetRoomLogs", |w| {
        w.int(page).int(PAGE_SIZE).int(level).int(source).str(query);
    });
}

pub enum LogsAction {
    OpenMenu(&'static str),
    FocusInput(&'static str, String),
}

#[derive(Default)]
pub struct RoomLogs {
    pub view: Option<PagedWindow<LogRow>>,
    page: Option<WiredLogPage>,
    user_request_pending: bool,
    last_refresh: f64,
    pub filter: String,
}

impl RoomLogs {
    pub fn user_request(&mut self) {
        self.user_request_pending = true;
    }

    pub fn is_showing(&self) -> bool {
        self.view.as_ref().is_some_and(PagedWindow::is_showing)
    }

    pub fn on_page(&mut self, env: &Env, layout: &Node, table: &Node, page: WiredLogPage, screen: (i32, i32)) {
        if page.amount != PAGE_SIZE || (!self.is_showing() && !self.user_request_pending) {
            return;
        }
        let silent = !self.user_request_pending;
        self.page = Some(page);
        let view = self.view.get_or_insert_with(|| {
            let columns = vec![
                Column::new(
                    env.loc_or("wiredmenu.logs_overview.col.timestamp", "wiredmenu.logs_overview.col.timestamp"),
                    0.2,
                    Align::Center,
                ),
                Column::new(env.loc_or("wiredmenu.logs_overview.col.source", "wiredmenu.logs_overview.col.source"), 0.08, Align::Center),
                Column::new(env.loc_or("wiredmenu.logs_overview.col.level", "wiredmenu.logs_overview.col.level"), 0.08, Align::Center),
                Column::new(env.loc_or("wiredmenu.logs_overview.col.message", "wiredmenu.logs_overview.col.message"), 0.64, Align::Center),
            ];
            let mut view = PagedWindow::new(layout, table, "logs_", columns, false);
            if let Some(b) = view.window.root.find_mut(AUTO_REFRESH) {
                b.state = State::Selected;
            }
            view
        });
        let Some(page) = self.page.as_ref() else { return };
        if !silent {
            let root = &mut view.window.root;
            if let Some(m) = root.find_mut(SOURCE_MENU) {
                ui::dropmenu::select(m, (page.source_filter + 1).max(0) as usize);
            }
            if let Some(m) = root.find_mut(LEVEL_MENU) {
                ui::dropmenu::select(m, (page.level_filter + 1).max(0) as usize);
            }
            self.filter = page.query.clone().unwrap_or_default();
            super::set_caption(root, FILTER_INPUT, self.filter.clone());
        }
        let last = last_page(page.total_entries, PAGE_SIZE);
        let text = env.loc_or("wiredmenu.logs_overview.bottom_text", "wiredmenu.logs_overview.bottom_text");
        view.page_loaded(page.current_page, last, page.total_entries, &text);
        let rows = page
            .entries
            .iter()
            .map(|e| LogRow {
                source: env.loc(&format!("wiredmenu.logs_overview.log_source.{}", e.source)),
                level: env.loc(&format!("wiredmenu.logs_overview.log_level.{}", e.level)),
                entry: e.clone(),
            })
            .collect();
        view.table.set_rows(rows, env.now);
        if !silent {
            view.table.reset_scrolling_next_update();
        }
        view.show(screen);
        self.user_request_pending = false;
    }

    fn menu_option(&self, menu: &str) -> i32 {
        let selection = self.view.as_ref().and_then(|v| v.window.root.find(menu)).and_then(ui::dropmenu::selection).unwrap_or(0);
        selection as i32 - 1
    }

    fn request_with_filters(
        &mut self,
        env: &mut Env,
        page_no: i32,
        source: Option<i32>,
        level: Option<i32>,
        query: Option<String>,
        silent: bool,
    ) -> bool {
        let Some(view) = self.view.as_mut() else { return false };
        if !view.request_page(page_no, env.now, REQUEST_PAGE_RATELIMIT_MS) {
            return false;
        }
        let Some(page) = self.page.as_ref() else { return false };
        let source = source.unwrap_or(page.source_filter);
        let level = level.unwrap_or(page.level_filter);
        if !silent {
            self.user_request_pending = true;
        }
        request(env, page_no, level, source, &query.unwrap_or_default());
        self.reload_paging(env);
        true
    }

    fn reload_paging(&mut self, env: &Env) {
        let (Some(view), Some(page)) = (self.view.as_mut(), self.page.as_ref()) else { return };
        let text = env.loc_or("wiredmenu.logs_overview.bottom_text", "wiredmenu.logs_overview.bottom_text");
        view.page_loaded(page.current_page, last_page(page.total_entries, PAGE_SIZE), page.total_entries, &text);
    }

    pub fn update_filters(&mut self, env: &mut Env) {
        let can = self.view.as_ref().is_some_and(|v| v.can_request(false, env.now, REQUEST_PAGE_RATELIMIT_MS));
        if !can {
            return;
        }
        self.last_refresh = env.now;
        let (source, level, query) = (self.menu_option(SOURCE_MENU), self.menu_option(LEVEL_MENU), self.filter.clone());
        self.request_with_filters(env, 1, Some(source), Some(level), Some(query), false);
    }

    pub fn update(&mut self, env: &mut Env) {
        if !self.is_showing() || self.last_refresh > env.now - REFRESH_MS {
            return;
        }
        self.last_refresh = env.now;
        let auto = self.view.as_ref().and_then(|v| v.window.root.find(AUTO_REFRESH)).is_some_and(|b| b.state == State::Selected);
        let Some(page) = self.page.clone().filter(|_| auto) else { return };
        self.request_with_filters(env, page.current_page, Some(page.source_filter), Some(page.level_filter), page.query.clone(), true);
    }

    pub fn navigate(&mut self, env: &mut Env, nav: Nav, typed: Option<&str>) {
        let Some(page) = self.page.clone() else { return };
        let last = last_page(page.total_entries, PAGE_SIZE);
        let target = match nav {
            Nav::First => Some(1),
            Nav::Previous => Some(page.current_page - 1),
            Nav::Next => Some(page.current_page + 1),
            Nav::Last => Some(last),
            Nav::Refresh => Some(page.current_page),
            Nav::PageInput => {
                let (shown, wanted) = PagedWindow::<LogRow>::input_page(typed.unwrap_or_default(), page.current_page, last);
                if let Some(v) = self.view.as_mut() {
                    super::set_caption(&mut v.window.root, super::paged::PAGE_INPUT, shown.to_string());
                }
                wanted
            }
            Nav::Close => {
                if let Some(v) = self.view.as_mut() {
                    v.hide();
                }
                None
            }
        };
        if let Some(p) = target {
            self.request_with_filters(env, p, None, None, None, false);
        }
    }

    pub fn click(&mut self, env: &mut Env, path: &[String]) -> Option<LogsAction> {
        let name = path.last()?.as_str();
        if self.view.as_ref()?.window.root.find(name).is_some_and(|n| n.state == State::Disabled) {
            return None;
        }
        if let Some(nav) = Nav::of(name) {
            if nav == Nav::PageInput {
                let current = self.page.as_ref().map(|p| p.current_page.to_string()).unwrap_or_default();
                return Some(LogsAction::FocusInput(super::paged::PAGE_INPUT, current));
            }
            self.navigate(env, nav, None);
            return None;
        }
        match name {
            AUTO_REFRESH => {
                if let Some(b) = self.view.as_mut()?.window.root.find_mut(AUTO_REFRESH) {
                    b.state = if b.state == State::Selected { State::Default } else { State::Selected };
                }
                None
            }
            SOURCE_MENU => Some(LogsAction::OpenMenu(SOURCE_MENU)),
            LEVEL_MENU => Some(LogsAction::OpenMenu(LEVEL_MENU)),
            FILTER_INPUT => Some(LogsAction::FocusInput(FILTER_INPUT, self.filter.clone())),
            _ => None,
        }
    }

    pub fn picked(&mut self, env: &mut Env, menu: &str, index: usize) {
        if !self.view.as_ref().is_some_and(|v| v.can_request(false, env.now, REQUEST_PAGE_RATELIMIT_MS)) {
            return;
        }
        if let Some(m) = self.view.as_mut().and_then(|v| v.window.root.find_mut(menu)) {
            ui::dropmenu::select(m, index);
        }
        self.update_filters(env);
    }
}
