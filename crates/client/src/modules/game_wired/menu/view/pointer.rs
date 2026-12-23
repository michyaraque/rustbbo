use proto::messages::WiredErrorData;
use ui::window::Window;

use super::super::chests::ChestsAction;
use super::super::inspection::InspectionAction;
use super::super::link::TabId;
use super::super::monitor::MonitorAction;
use super::super::overview::OverviewAction;
use super::super::settings::{SettingsAction, SettingsTab};
use super::super::{Env, search, set_caption};
use super::cells::TableId;
use super::{ConfirmText, Focusing, View, index};
use crate::host::ConfirmAction;
use crate::modules::game_wired::variables::Listener;
use crate::modules::game_wired::varpick::PickerEvent;
use crate::windows::dropdown::DropPopup;

const ERROR_INFO_EXTRA_HEIGHT: i32 = 48;
const WHEEL_STEP: i32 = 20;

impl View {
    fn windows_contain(&self, state: &ui::window::Frame, x: i32, y: i32) -> bool {
        self.window.accepts(state, x, y) || self.error_info.as_ref().is_some_and(|w| w.accepts(state, x, y))
    }

    pub fn press(&mut self, env: &mut Env, x: i32, y: i32) {
        if let Some(info) = self.error_info.as_ref().filter(|w| w.accepts(&env.ctx.state.ui, x, y)) {
            if info.drag_handle(x, y) {
                self.drag = Some((true, x - info.origin.0, y - info.origin.1));
            }
            return;
        }
        if !self.window.accepts(&env.ctx.state.ui, x, y) {
            for id in TableId::ALL {
                self.table_away(id);
            }
            return;
        }
        if self.window.drag_handle(x, y) {
            self.drag = Some((false, x - self.window.origin.0, y - self.window.origin.1));
        }
        let path = self.window.hit(x, y).unwrap_or_default();
        let tab = self.active;
        for id in TableId::ALL {
            if Some(id.tab()) != tab {
                continue;
            }
            match id {
                TableId::List => {}
                TableId::Inspection => with_tab!(self, TabId::Inspection, |n| self.inspection.press(env, n, &path)),
                TableId::Monitor => drop(self.monitor.table.press_or_away(&path)),
                TableId::Chests => drop(self.chests.table.press_or_away(&path)),
                TableId::Properties | TableId::Texts => {}
            }
        }
        if tab == Some(TabId::Overview) {
            with_tab!(self, TabId::Overview, |n| self.overview.press(env, n, &path));
        }
        if self.editing.is_some() && !path.iter().any(|p| p.ends_with("input")) {
            self.cancel_cell();
            env.ctx.state.focus = None;
        }
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        match self.drag {
            Some((true, dx, dy)) => {
                if let Some(w) = self.error_info.as_mut() {
                    w.origin = (x - dx, y - dy);
                }
            }
            Some((false, dx, dy)) => self.window.origin = (x - dx, y - dy),
            None => {}
        }
        self.window.hover(x, y, false);
        if let Some(w) = self.error_info.as_mut() {
            w.hover(x, y, false);
        }
        if let Some(p) = self.popup.as_mut() {
            p.window.hover(x, y, false);
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) {
        if self.window.contains(x, y) && self.window.scroll_at(x, y, -steps * WHEEL_STEP) {
            self.relayout = true;
        }
    }

    pub fn click(&mut self, env: &mut Env, x: i32, y: i32) -> Option<ConfirmText> {
        if let Some(popup) = self.popup.take() {
            if let Some(i) = popup.picked(x, y) {
                self.picked(env, popup.menu, i);
            }
            if popup.window.contains(x, y) {
                return None;
            }
        }
        if let Some(info) = self.error_info.as_ref().filter(|w| w.accepts(&env.ctx.state.ui, x, y)) {
            if info.hit(x, y).is_some_and(|p| p.iter().any(|n| n == "header_button_close")) {
                self.error_info = None;
            }
            return None;
        }
        if !self.windows_contain(&env.ctx.state.ui, x, y) {
            return None;
        }
        let path = self.window.hit(x, y)?;
        let name = path.last()?.clone();
        if name == "header_button_close" {
            self.hide(env);
            return None;
        }
        if let Some(tab) = TabId::ALL.into_iter().find(|t| t.button() == name) {
            self.select_tab(env, tab);
            return None;
        }
        let tab = self.active?;
        let local = self.window.rect_of(&name).map(|r| (x - r.x, y - r.y));
        if tab == TabId::Inspection {
            with_tab!(self, tab, |n| self.inspection.click_outside_bubble(n, &path));
        }
        match tab {
            TabId::Monitor => {
                let mut action = None;
                with_tab!(self, tab, |n| action = self.monitor.click(env, n, &path, local));
                match action {
                    Some(MonitorAction::ShowError(e)) => self.show_error(env, &e),
                    Some(MonitorAction::RoomLogs) => self.room_logs_requested = true,
                    None => {}
                }
                None
            }
            TabId::Overview => {
                let mut action = None;
                with_tab!(self, tab, |n| action = self.overview.click(env, n, &name));
                action.and_then(|a| match a {
                    OverviewAction::ConfirmDeleteAll => Some((
                        ConfirmAction::WiredDeleteAllHolders,
                        "${wiredmenu.variable_overview.delete_all.title}",
                        "${wiredmenu.variable_overview.delete_all.desc}",
                    )),
                    OverviewAction::TooManyHolders => None,
                })
            }
            TabId::Inspection if path.iter().any(|part| part == search::CLEAR) => {
                self.type_search(env, "");
                self.focus = Some(Focusing::Search);
                None
            }
            TabId::Inspection => {
                let mut action = None;
                with_tab!(self, tab, |n| action = self.inspection.click(env, n, &name));
                match action {
                    Some(InspectionAction::CreateBubble) => self.requests.push((Listener::CreateBubble, true)),
                    Some(InspectionAction::NeedVariables { refresh }) => self.requests.push((Listener::Inspection, refresh)),
                    Some(InspectionAction::FocusValue(text)) => self.focus = Some(Focusing::Value(text)),
                    Some(InspectionAction::FocusSearch) => self.focus = Some(Focusing::Search),
                    Some(InspectionAction::Created(v)) => {
                        let room = env.room_id();
                        env.history().add(room, &v);
                    }
                    None => {}
                }
                if path.iter().any(|p| p == "input_field_region" || p == crate::modules::game_wired::varpick::INPUT)
                    && let Some(anchor) = self.window.rect_of("var_picker_container")
                {
                    let texts = |k: &str| env.loc(k);
                    if let PickerEvent::Focus(text) = self.inspection.var_picker.expand(anchor, &texts) {
                        self.focus = Some(Focusing::Picker(text));
                    }
                    with_tab!(self, tab, |n| self.inspection.refresh_picker(n));
                }
                self.update_loading(env, tab);
                None
            }
            TabId::Chests => {
                let loading = self.loading[index(tab)];
                let mut action = None;
                with_tab!(self, tab, |n| action = self.chests.click(env, n, &path, loading));
                action.map(|ChestsAction::ConfirmLockAll| {
                    (
                        ConfirmAction::WiredLockAllChests,
                        "${wiredmenu.chests.chest_control.lock_all.warning.title}",
                        "${wiredmenu.chests.chest_control.lock_all.warning.desc}",
                    )
                })
            }
            TabId::Settings => {
                let mut action = None;
                with_tab!(self, tab, |n| action = self.settings.click(env, n, &name));
                match action {
                    Some(SettingsAction::ConfirmRollback) => Some((
                        ConfirmAction::WiredRollback,
                        "${wiredmenu.settings.room_state.roll_back}",
                        "${wiredmenu.settings.room_state.roll_back.warning}",
                    )),
                    Some(SettingsAction::OpenMenu(menu)) => {
                        if let Some(boot) = env.ctx.state.boot.clone() {
                            self.popup =
                                DropPopup::open(&boot.content.ui, &mut env.ctx.state.text, &self.window, menu, env.ctx.state.ui.desktop);
                        }
                        None
                    }
                    Some(SettingsAction::PreferencesChanged) => {
                        self.store_preferences(env);
                        None
                    }
                    None => None,
                }
            }
            TabId::Info => None,
        }
    }

    fn store_preferences(&mut self, env: &Env) {
        if let Some(n) = self.window.root.find(&TabId::Settings.container()) {
            self.preferences = Some(SettingsTab::preferences(n, &env.preferences));
        }
    }

    fn picked(&mut self, env: &mut Env, menu: &'static str, index: usize) {
        let mut style = false;
        with_tab!(self, TabId::Settings, |n| style = self.settings.picked(env, n, menu, index));
        if style {
            self.store_preferences(env);
        }
    }

    fn show_error(&mut self, env: &mut Env, error: &WiredErrorData) {
        let Some(boot) = env.ctx.state.boot.clone() else { return };
        let mut window = self.error_info.take().unwrap_or_else(|| Window::new(boot.content.ui.wired_menu.error_info.root.clone()));
        set_caption(&mut window.root, "error_name", error.error_name.clone());
        if let Some(icon) = window.root.find_mut("type_icon") {
            icon.vars.insert("asset_uri".into(), format!("icon_wired_{}_png", error.category.to_lowercase()).into());
        }
        set_caption(&mut window.root, "error_text", env.loc(&format!("wiredmenu.error_info.{}", error.error_id)));
        crate::windows::autosize(&mut window, &boot.content.ui, &mut env.ctx.state.text);
        let contents = window.root.find("contents").map_or(0, |c| c.rect.h);
        let w = window.root.rect.w;
        window.root.resize(w, contents + ERROR_INFO_EXTRA_HEIGHT);
        window.arrange();
        window.origin = (window.origin.0.max(-window.root.rect.x), window.origin.1.max(-window.root.rect.y));
        window.visible = true;
        self.error_info = Some(window);
    }
}
