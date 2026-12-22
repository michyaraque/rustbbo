use proto::messages::{ENTITY_TYPE_USER, VariableOwner, VariableOwnersPage, WiredVariable};
use ui::layout::Node;
use ui::skin::State;

use super::inspection::{ValueTexts, value_cell};
use super::paged::{Nav, PAGE_INPUT, PagedWindow, last_page};
use crate::windows::table::{Align, Cell, Column, TableEvent, TableRow};
use super::{Env, set_caption};

pub const PAGE_SIZE: i32 = 50;
const REQUEST_PAGE_RATELIMIT_MS: f64 = 280.0;
pub const USER_TYPE_MENU: &str = "user_type_menu";
pub const SORT_TYPE_MENU: &str = "sort_type_menu";
const NO_FILTER: i32 = -1;

pub fn user_type_selection(filter: i32) -> usize {
    match filter {
        4 => 3,
        1 | 2 => filter as usize,
        _ => 0,
    }
}

pub fn user_type_filter(selection: usize) -> i32 {
    match selection {
        3 => 4,
        1 | 2 => selection as i32,
        _ => NO_FILTER,
    }
}

pub fn request(env: &mut Env, variable_id: &str, page: i32, sort: i32, user_type: i32) {
    env.send("WiredGetVariableOwnersPage", |w| {
        w.str(variable_id).int(page).int(PAGE_SIZE).int(sort).int(user_type);
    });
}

pub struct OwnerRow {
    owner: VariableOwner,
    variable: WiredVariable,
    kind: String,
    manage: String,
    texts: ValueTexts,
}

impl TableRow for OwnerRow {
    fn id(&self) -> String {
        format!("{}-{}", self.owner.entity_type, self.owner.entity_id)
    }

    fn cell(&self, column: usize) -> Cell {
        let s = &self.owner.storage;
        match column {
            0 => Cell::text(self.kind.clone()),
            1 if self.owner.entity_type == ENTITY_TYPE_USER => Cell::link(self.owner.entity_name.clone()).inspectable(false, None),
            1 => Cell::text(self.owner.entity_name.clone()).inspectable(false, None),
            2 => Cell::text(s.creation_time_text.clone()).inspectable(false, None),
            3 => Cell::text(s.last_update_time_text.clone()).inspectable(false, None),
            4 => value_cell(&self.variable, s.value, &self.texts, false, false),
            5 => Cell::link(self.manage.clone()),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        let (s, o) = (&self.owner.storage, &old.owner.storage);
        match column {
            2 => s.creation_time != o.creation_time,
            3 => s.last_update_time != o.last_update_time,
            4 => s.value != o.value || self.variable.has_value != old.variable.has_value,
            _ => false,
        }
    }
}

pub enum OwnersAction {
    OpenMenu(&'static str),
    FocusInput(String),
}

#[derive(Default)]
pub struct VariableOwners {
    pub view: Option<PagedWindow<OwnerRow>>,
    page: Option<VariableOwnersPage>,
    variable: Option<WiredVariable>,
}

impl VariableOwners {
    pub fn on_page(
        &mut self,
        env: &Env,
        layout: &Node,
        table: &Node,
        page: VariableOwnersPage,
        variable: WiredVariable,
        screen: (i32, i32),
    ) {
        self.page = Some(page);
        self.variable = Some(variable);
        let view = self.view.get_or_insert_with(|| {
            let col = |key: &str, f: f32| Column::new(env.loc_or(key, key), f, Align::Center);
            let columns = vec![
                col("wiredmenu.variable_management.col.usertype", 0.1),
                col("wiredmenu.variable_management.col.name", 0.18),
                col("wiredmenu.variable_management.col.creation_time", 0.21),
                col("wiredmenu.variable_management.col.last_update_time", 0.21),
                col("wiredmenu.variable_management.col.value", 0.18),
                col("wiredmenu.variable_management.col.manage", 0.12),
            ];
            PagedWindow::new(layout, table, "own_", columns, true)
        });
        let (Some(page), Some(variable)) = (self.page.as_ref(), self.variable.as_ref()) else { return };
        let root = &mut view.window.root;
        set_caption(root, "variable_name_value", variable.name.clone());
        if let Some(m) = root.find_mut(USER_TYPE_MENU) {
            ui::dropmenu::select(m, user_type_selection(page.user_type_filter));
        }
        if let Some(m) = root.find_mut(SORT_TYPE_MENU) {
            ui::dropmenu::select(m, page.sort_type_filter.max(0) as usize);
        }
        let text = env.loc_or("wiredmenu.variable_management.bottom_text", "wiredmenu.variable_management.bottom_text");
        view.page_loaded(page.current_page, last_page(page.total_entries, PAGE_SIZE), page.total_entries, &text);
        let texts = ValueTexts::new(env);
        let manage = env.loc("wiredmenu.variable_management.manage");
        let rows = page
            .owners
            .iter()
            .map(|o| OwnerRow {
                kind: env.loc(&format!("wiredfurni.params.usertype.{}", o.entity_type)),
                owner: o.clone(),
                variable: variable.clone(),
                manage: manage.clone(),
                texts: texts.clone(),
            })
            .collect();
        view.table.set_rows(rows, env.now);
        view.table.reset_scrolling_next_update();
        view.show(screen);
    }

    fn selection(&self, menu: &str) -> usize {
        self.view.as_ref().and_then(|v| v.window.root.find(menu)).and_then(ui::dropmenu::selection).unwrap_or(0)
    }

    fn request_with_filters(&mut self, env: &mut Env, page_no: i32, sort: Option<i32>, user_type: Option<i32>) -> bool {
        let Some(view) = self.view.as_mut() else { return false };
        if !view.request_page(page_no, env.now, REQUEST_PAGE_RATELIMIT_MS) {
            return false;
        }
        let Some(page) = self.page.clone() else { return false };
        request(env, &page.variable_id, page_no, sort.unwrap_or(page.sort_type_filter), user_type.unwrap_or(page.user_type_filter));
        let text = env.loc_or("wiredmenu.variable_management.bottom_text", "wiredmenu.variable_management.bottom_text");
        if let Some(view) = self.view.as_mut() {
            view.page_loaded(page.current_page, last_page(page.total_entries, PAGE_SIZE), page.total_entries, &text);
        }
        true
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
                let (shown, wanted) = PagedWindow::<OwnerRow>::input_page(typed.unwrap_or_default(), page.current_page, last);
                if let Some(v) = self.view.as_mut() {
                    set_caption(&mut v.window.root, PAGE_INPUT, shown.to_string());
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
            self.request_with_filters(env, p, None, None);
        }
    }

    pub fn press(&mut self, path: &[String]) {
        if let Some(v) = self.view.as_mut() {
            v.table.press_or_away(path);
        }
    }

    pub fn click(&mut self, env: &mut Env, path: &[String]) -> Option<OwnersAction> {
        let view = self.view.as_ref()?;
        if let Some(TableEvent::Link(row, column)) = view.table.click(path) {
            let owner = view.table.rows().get(row)?.owner.clone();
            match column {
                1 => env.send("GetExtendedProfile", |w| {
                    w.int(owner.entity_id).bool(true);
                }),
                5 => env.send("WiredGetUserPermanentVariables", |w| {
                    w.int(owner.entity_type).int(owner.entity_id);
                }),
                _ => {}
            }
            return None;
        }
        let name = path.last()?.as_str();
        if view.window.root.find(name).is_some_and(|n| n.state == State::Disabled) {
            return None;
        }
        if let Some(nav) = Nav::of(name) {
            if nav == Nav::PageInput {
                return Some(OwnersAction::FocusInput(self.page.as_ref().map(|p| p.current_page.to_string()).unwrap_or_default()));
            }
            self.navigate(env, nav, None);
            return None;
        }
        match name {
            USER_TYPE_MENU if view.can_request(false, env.now, REQUEST_PAGE_RATELIMIT_MS) => Some(OwnersAction::OpenMenu(USER_TYPE_MENU)),
            SORT_TYPE_MENU if view.can_request(false, env.now, REQUEST_PAGE_RATELIMIT_MS) => Some(OwnersAction::OpenMenu(SORT_TYPE_MENU)),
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
        let (sort, user) = (self.selection(SORT_TYPE_MENU) as i32, user_type_filter(self.selection(USER_TYPE_MENU)));
        self.request_with_filters(env, 1, Some(sort), Some(user));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_type_menu_maps_bots_to_the_last_entry() {
        assert_eq!(user_type_selection(4), 3);
        assert_eq!(user_type_selection(-1), 0);
        assert_eq!(user_type_filter(3), 4);
        assert_eq!(user_type_filter(0), -1);
        assert_eq!(user_type_filter(2), 2);
    }
}
