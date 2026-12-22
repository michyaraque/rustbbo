use proto::messages::{
    VariableHolders, WiredErrorData, WiredObjectInspection, WiredPreferences, WiredRoomSettings, WiredRoomStats, WiredTransactionLogList,
    WiredVariable,
};
use ui::layout::Node;
use ui::skin::State as SkinState;
use ui::window::Window;

use super::chests::{ChestsAction, ChestsTab};
use super::inspection::{InspectionAction, InspectionTab, Preview};
use super::link::{Route, TabId};
use super::monitor::{MonitorAction, MonitorTab};
use super::overview::{OverviewAction, OverviewTab};
use super::preview::{FULL_BODY, Previewer, Subject};
use super::settings::{SettingsAction, SettingsTab};
use crate::windows::table::{Table, TableEvent};
use crate::modules::game_wired::variables::Listener;
use crate::modules::game_wired::varpick::PickerEvent;
use super::{Env, NOTIFICATION_ICON, notify, set_caption, set_visible};
use crate::content::UiContent;
use crate::windows::dropdown::DropPopup;
use crate::host::{ConfirmAction, Frame, State};
use crate::windows::WindowPainter;

pub const PREVIEW_SLOT: &str = "preview_image_bitmap";
const PREVIEW_PARENT: &str = "preview_border";

const FRAME: &str = "wiredmenu_frame";
const LOADING: &str = "loading_view";
const TAB_SELECTOR: &str = "_SELECTOR";
const ERROR_INFO_EXTRA_HEIGHT: i32 = 48;
const WHEEL_STEP: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableId {
    Monitor,
    List,
    Properties,
    Texts,
    Inspection,
    Chests,
}

impl TableId {
    const ALL: [TableId; 6] = [Self::Monitor, Self::List, Self::Properties, Self::Texts, Self::Inspection, Self::Chests];

    fn tab(self) -> TabId {
        match self {
            Self::Monitor => TabId::Monitor,
            Self::List | Self::Properties | Self::Texts => TabId::Overview,
            Self::Inspection => TabId::Inspection,
            Self::Chests => TabId::Chests,
        }
    }

    fn container(self) -> &'static str {
        match self {
            Self::Monitor => "log_table_container",
            Self::List => "variable_list_container",
            Self::Properties => "variable_properties_table_container",
            Self::Texts => "variable_texts_table_container",
            Self::Inspection => "variable_values_table_container",
            Self::Chests => "logs_table_container",
        }
    }
}

pub type ConfirmText = (ConfirmAction, &'static str, &'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focusing {
    Value(String),
    Picker(String),
}

pub struct View {
    window: Window,
    error_info: Option<Window>,
    popup: Option<DropPopup>,
    active: Option<TabId>,
    viewing: bool,
    shown: bool,
    loading: [bool; 6],
    drag: Option<(bool, i32, i32)>,
    editing: Option<TableId>,
    relayout: bool,
    requests: Vec<(Listener, bool)>,
    pub focus: Option<Focusing>,
    previewer: Previewer,
    room_logs_requested: bool,
    preferences: Option<WiredPreferences>,
    monitor: MonitorTab,
    overview: OverviewTab,
    inspection: InspectionTab,
    chests: ChestsTab,
    settings: SettingsTab,
}

fn index(tab: TabId) -> usize {
    TabId::ALL.iter().position(|t| *t == tab).unwrap_or(0)
}

fn container(window: &mut Window, tab: TabId) -> Option<&mut Node> {
    window.root.find_mut(&tab.container())
}

macro_rules! with_tab {
    ($self:ident, $tab:expr, |$node:ident| $body:expr) => {{
        let tab = $tab;
        if let Some($node) = container(&mut $self.window, tab) {
            $body;
            $self.relayout = true;
        }
    }};
}

impl View {
    pub fn new(root: &Node, table: &Node, picker: &Node, env: &mut Env) -> Option<Self> {
        let mut view = Self {
            window: Window::new(root.clone()),
            error_info: None,
            popup: None,
            active: None,
            viewing: false,
            shown: false,
            loading: [false; 6],
            drag: None,
            editing: None,
            relayout: true,
            requests: Vec::new(),
            focus: None,
            previewer: Previewer::default(),
            room_logs_requested: false,
            preferences: None,
            monitor: MonitorTab::new(table, env),
            overview: OverviewTab::new(table, env),
            inspection: InspectionTab::new(table, picker, env),
            chests: ChestsTab::new(table, env),
            settings: SettingsTab::default(),
        };
        view.window.visible = false;
        let screen = env.ctx.state.screen.size();
        view.window.center(screen);
        with_tab!(view, TabId::Inspection, |node| view.inspection.create(env, node));
        with_tab!(view, TabId::Settings, |node| view.settings.create(env, node));
        for tab in TabId::ALL {
            set_visible(&mut view.window.root, &tab.container(), false);
        }
        view.update_loading(env, TabId::Settings);
        view.align_tabs();
        view.select_tab(env, TabId::ALL.into_iter().find(|t| t.enabled()).unwrap_or(TabId::Monitor));
        Some(view)
    }

    fn align_tabs(&mut self) {
        let Some(selector) = self.window.root.find_tag_mut(TAB_SELECTOR) else { return };
        let enabled = TabId::ALL.iter().filter(|t| t.enabled()).count().max(1) as i32;
        let width = selector.rect.w / enabled;
        for tab in TabId::ALL {
            let Some(button) = selector.find_mut(&tab.button()) else { continue };
            if tab.enabled() {
                let h = button.rect.h;
                button.resize(width, h);
            } else {
                button.visible = false;
                let h = button.rect.h;
                button.resize(0, h);
            }
        }
        self.window.arrange();
    }

    pub fn is_showing(&self) -> bool {
        self.shown
    }

    pub fn show(&mut self, env: &mut Env) {
        self.shown = true;
        self.window.visible = true;
        if !self.viewing {
            self.viewing = true;
            if let Some(tab) = self.active {
                self.start_viewing(env, tab);
            }
        }
    }

    pub fn hide(&mut self, env: &mut Env) {
        if !self.shown {
            return;
        }
        self.shown = false;
        self.window.visible = false;
        self.popup = None;
        if self.viewing {
            if let Some(tab) = self.active {
                self.stop_viewing(env, tab);
            }
            self.viewing = false;
        }
    }

    pub fn take_variable_requests(&mut self) -> Vec<(Listener, bool)> {
        std::mem::take(&mut self.requests)
    }

    pub fn take_preferences(&mut self) -> Option<WiredPreferences> {
        self.preferences.take()
    }

    fn ready(&self, tab: TabId) -> bool {
        match tab {
            TabId::Monitor => self.monitor.ready(),
            TabId::Overview => self.overview.ready(),
            TabId::Inspection => self.inspection.ready(),
            TabId::Chests => self.chests.ready(),
            TabId::Settings => self.settings.ready(),
            TabId::Info => true,
        }
    }

    fn initialize(&mut self, env: &mut Env, tab: TabId) {
        match tab {
            TabId::Monitor => with_tab!(self, tab, |n| self.monitor.initialize(env, n)),
            TabId::Overview => with_tab!(self, tab, |n| self.overview.initialize(env, n)),
            TabId::Inspection => with_tab!(self, tab, |n| self.inspection.initialize(env, n)),
            TabId::Chests => with_tab!(self, tab, |n| self.chests.initialize(env, n)),
            TabId::Settings => with_tab!(self, tab, |n| self.settings.initialize(env, n)),
            TabId::Info => {}
        }
    }

    fn update_loading(&mut self, env: &mut Env, tab: TabId) {
        let ready = self.ready(tab);
        let i = index(tab);
        if self.loading[i] && ready {
            self.initialize(env, tab);
        }
        self.loading[i] = !ready;
        let viewing = self.viewing && self.active == Some(tab);
        let shown = self.window.root.find(LOADING).is_some_and(|n| n.visible);
        if viewing && shown != self.loading[i] {
            set_visible(&mut self.window.root, LOADING, self.loading[i]);
            let title = env.loc(if self.loading[i] { "wiredmenu.title.loading" } else { "wiredmenu.title" });
            if let Some(frame) = self.window.root.find_mut(FRAME) {
                frame.set_caption(&title);
            }
            self.relayout = true;
        }
    }

    fn start_viewing(&mut self, env: &mut Env, tab: TabId) {
        match tab {
            TabId::Monitor => self.monitor.start_viewing(env),
            TabId::Overview => {
                self.overview.start_viewing(env);
                self.requests.push((Listener::Overview, true));
            }
            TabId::Inspection => self.inspection.start_viewing(env),
            TabId::Chests => self.chests.start_viewing(env),
            TabId::Settings | TabId::Info => {}
        }
        if tab != TabId::Inspection && tab != TabId::Settings && tab != TabId::Info {
            self.update_loading(env, tab);
        }
    }

    fn stop_viewing(&mut self, env: &mut Env, tab: TabId) {
        match tab {
            TabId::Overview => self.overview.stop_viewing(),
            TabId::Inspection => with_tab!(self, tab, |n| self.inspection.stop_viewing(n)),
            _ => {}
        }
        let _ = env;
        if self.loading[index(tab)] {
            set_visible(&mut self.window.root, LOADING, false);
        }
    }

    pub fn select_tab_key(&mut self, env: &mut Env, key: &str) -> Option<TabId> {
        let tab = TabId::from_key(key).filter(|t| t.enabled())?;
        self.select_tab(env, tab);
        Some(tab)
    }

    pub fn select_tab(&mut self, env: &mut Env, tab: TabId) {
        if !tab.enabled() || self.active == Some(tab) {
            return;
        }
        for t in TabId::ALL {
            if let Some(b) = self.window.root.find_mut(&t.button()) {
                b.state = if t == tab { SkinState::Selected } else { SkinState::Default };
            }
        }
        if let Some(old) = self.active {
            if self.viewing {
                self.stop_viewing(env, old);
            }
            set_visible(&mut self.window.root, &old.container(), false);
        }
        self.active = Some(tab);
        set_visible(&mut self.window.root, &tab.container(), true);
        if self.viewing {
            self.start_viewing(env, tab);
        }
        let title = env.loc_or(&format!("wiredmenu.{}.title", tab.key()), tab.key());
        set_caption(&mut self.window.root, "header_title", title);
        self.relayout = true;
    }

    pub fn route(&mut self, env: &mut Env, route: &Route) {
        let viewing = self.viewing;
        match route {
            Route::InspectFurni(id) => {
                let mut fetched = false;
                with_tab!(self, TabId::Inspection, |n| fetched = self.inspection.inspect_furni(env, n, *id, true, viewing));
                if fetched {
                    self.update_loading(env, TabId::Inspection);
                }
            }
            Route::InspectUser(index) => {
                let mut fetched = false;
                with_tab!(self, TabId::Inspection, |n| fetched = self.inspection.inspect_user(env, n, *index, true, viewing));
                if fetched {
                    self.update_loading(env, TabId::Inspection);
                }
            }
            Route::Variable(name) => with_tab!(self, TabId::Overview, |n| self.overview.jump_to(env, n, name)),
        }
    }

    pub fn furni_selected(&mut self, env: &mut Env, id: i32) {
        if self.active == Some(TabId::Inspection) {
            let viewing = self.viewing;
            let mut fetched = false;
            with_tab!(self, TabId::Inspection, |n| fetched = self.inspection.inspect_furni(env, n, id, false, viewing));
            if fetched {
                self.update_loading(env, TabId::Inspection);
            }
        }
    }

    pub fn user_selected(&mut self, env: &mut Env, index: i32) {
        if self.active == Some(TabId::Inspection) {
            let viewing = self.viewing;
            let mut fetched = false;
            with_tab!(self, TabId::Inspection, |n| fetched = self.inspection.inspect_user(env, n, index, false, viewing));
            if fetched {
                self.update_loading(env, TabId::Inspection);
            }
        }
    }

    pub fn permissions_updated(&mut self, env: &mut Env) {
        with_tab!(self, TabId::Monitor, |n| self.monitor.permissions_updated(env, n));
        with_tab!(self, TabId::Inspection, |n| self.inspection.permissions_updated(env, n));
        with_tab!(self, TabId::Chests, |n| self.chests.permissions_updated(env, n));
        with_tab!(self, TabId::Settings, |n| self.settings.permissions_updated(env, n));
    }

    pub fn variables(&mut self, env: &mut Env, listener: Listener, list: &[WiredVariable]) {
        match listener {
            Listener::Overview => {
                self.overview.on_variables(list);
                if self.loading[index(TabId::Overview)] {
                    self.update_loading(env, TabId::Overview);
                } else {
                    with_tab!(self, TabId::Overview, |n| self.overview.initialize(env, n));
                }
            }
            Listener::Inspection => {
                with_tab!(self, TabId::Inspection, |n| self.inspection.on_variables(env, n, list));
                self.update_loading(env, TabId::Inspection);
            }
            Listener::CreateBubble => {
                let room = env.room_id();
                with_tab!(self, TabId::Inspection, |n| self.inspection.open_create_bubble(n, list, room, &env.ctx.state.wired_variable_history))
            }
            Listener::Owners | Listener::Holder | Listener::HolderBubble | Listener::Editor => {}
        }
    }

    pub fn object_not_found(&mut self, env: &mut Env) {
        let mut changed = false;
        with_tab!(self, TabId::Inspection, |n| changed = self.inspection.on_not_found(env, n));
        if changed {
            self.update_loading(env, TabId::Inspection);
        }
    }

    pub fn room_stats(&mut self, env: &mut Env, stats: WiredRoomStats) {
        let loading = self.loading[index(TabId::Monitor)];
        with_tab!(self, TabId::Monitor, |n| self.monitor.on_stats(stats, loading, env, n));
        if loading {
            self.update_loading(env, TabId::Monitor);
        }
    }

    pub fn error_logs(&mut self, env: &mut Env, errors: Vec<WiredErrorData>) {
        let loading = self.loading[index(TabId::Monitor)];
        with_tab!(self, TabId::Monitor, |n| self.monitor.on_errors(errors, loading, env, n));
        if loading {
            self.update_loading(env, TabId::Monitor);
        }
    }

    pub fn room_settings(&mut self, env: &mut Env, settings: WiredRoomSettings) {
        self.settings.on_settings(settings);
        self.update_loading(env, TabId::Settings);
    }

    pub fn inspection_data(&mut self, env: &mut Env, data: WiredObjectInspection) {
        let mut action = None;
        with_tab!(self, TabId::Inspection, |n| action = self.inspection.on_data(n, data));
        if let Some(InspectionAction::NeedVariables { refresh }) = action {
            self.requests.push((Listener::Inspection, refresh));
            self.update_loading(env, TabId::Inspection);
        }
    }

    pub fn holders(&mut self, env: &mut Env, holders: VariableHolders) {
        if let Some(OverviewAction::TooManyHolders) = self.overview.on_holders(env, holders, self.viewing) {
            let text = env.loc("wiredmenu.variable_overview.highlight.error.too_many");
            notify(env, text, NOTIFICATION_ICON, None);
            with_tab!(self, TabId::Overview, |n| self.overview.stop_highlight(env, n));
        }
    }

    pub fn transaction_logs(&mut self, env: &mut Env, list: &WiredTransactionLogList) {
        let loading = self.loading[index(TabId::Chests)];
        with_tab!(self, TabId::Chests, |n| self.chests.on_logs(list, loading, env, n));
        if loading {
            self.update_loading(env, TabId::Chests);
        }
    }

    pub fn delete_all_confirmed(&mut self, env: &mut Env) {
        with_tab!(self, TabId::Overview, |n| self.overview.delete_confirmed(env, n));
    }

    pub fn lock_all_confirmed(&mut self, env: &mut Env) {
        let loading = self.loading[index(TabId::Chests)];
        with_tab!(self, TabId::Chests, |n| self.chests.lock_all_confirmed(env, n, loading));
    }

    pub fn update(&mut self, env: &mut Env) {
        let Some(tab) = self.active.filter(|_| self.viewing) else { return };
        match tab {
            TabId::Monitor => with_tab!(self, tab, |n| self.monitor.update(env, n)),
            TabId::Overview => {
                with_tab!(self, tab, |n| self.overview.picker.apply(n));
                if self.overview.wants_variables(env) {
                    self.requests.push((Listener::Overview, true));
                }
                self.overview.update(env);
            }
            TabId::Inspection => with_tab!(self, tab, |n| self.inspection.update(env, n)),
            TabId::Chests => {
                let loading = self.loading[index(tab)];
                with_tab!(self, tab, |n| self.chests.update(env, n, loading));
            }
            TabId::Settings | TabId::Info => {}
        }
    }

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

    fn table_away(&mut self, id: TableId) {
        match id {
            TableId::Monitor => self.monitor.table.click_away(),
            TableId::List => self.overview.list.click_away(),
            TableId::Properties => self.overview.properties.click_away(),
            TableId::Texts => self.overview.texts.click_away(),
            TableId::Inspection => self.inspection.table.click_away(),
            TableId::Chests => self.chests.table.click_away(),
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
            TabId::Inspection => {
                let mut action = None;
                with_tab!(self, tab, |n| action = self.inspection.click(env, n, &name));
                match action {
                    Some(InspectionAction::CreateBubble) => self.requests.push((Listener::CreateBubble, true)),
                    Some(InspectionAction::NeedVariables { refresh }) => self.requests.push((Listener::Inspection, refresh)),
                    Some(InspectionAction::FocusValue(text)) => self.focus = Some(Focusing::Value(text)),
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
                            self.popup = DropPopup::open(&boot.content.ui, &mut env.ctx.state.text, &self.window, menu, env.ctx.state.ui.desktop);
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

    fn table_mut(&mut self, id: TableId) -> TableRef<'_> {
        match id {
            TableId::Monitor => TableRef::Monitor(&mut self.monitor.table),
            TableId::List => TableRef::List(&mut self.overview.list),
            TableId::Properties => TableRef::Properties(&mut self.overview.properties),
            TableId::Texts => TableRef::Texts(&mut self.overview.texts),
            TableId::Inspection => TableRef::Inspection(&mut self.inspection.table),
            TableId::Chests => TableRef::Chests(&mut self.chests.table),
        }
    }

    pub fn double_click(&mut self, x: i32, y: i32) -> Option<String> {
        let path = self.window.hit(x, y)?;
        let tab = self.active?;
        for id in TableId::ALL.into_iter().filter(|t| t.tab() == tab) {
            let text = self.table_mut(id).double_click(&path);
            if text.is_some() {
                self.editing = Some(id);
                return text;
            }
        }
        None
    }

    pub fn typed(&mut self, text: Option<&str>) {
        let Some(id) = self.editing else { return };
        match text {
            Some(t) => self.table_mut(id).type_text(t),
            None => self.cancel_cell(),
        }
    }

    pub fn submit_cell(&mut self, env: &mut Env, text: &str) {
        let Some(id) = self.editing.take() else { return };
        let mut table = self.table_mut(id);
        table.type_text(text);
        if let Some(TableEvent::Edit { row, column, value }) = table.submit()
            && id == TableId::Inspection
        {
            self.inspection.edit(env, row, column, &value);
        }
    }

    pub fn cancel_cell(&mut self) {
        if let Some(id) = self.editing.take() {
            self.table_mut(id).cancel_edit();
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame, now: f64) {
        if !self.window.visible {
            return;
        }
        for id in TableId::ALL {
            let Some(node) = self.window.root.find(&id.tab().container()).and_then(|n| n.find(id.container())).cloned() else { continue };
            let mut table = match id {
                TableId::Monitor => TableRef::Monitor(&mut self.monitor.table),
                TableId::List => TableRef::List(&mut self.overview.list),
                TableId::Properties => TableRef::Properties(&mut self.overview.properties),
                TableId::Texts => TableRef::Texts(&mut self.overview.texts),
                TableId::Inspection => TableRef::Inspection(&mut self.inspection.table),
                TableId::Chests => TableRef::Chests(&mut self.chests.table),
            };
            table.sync_scroll(&node);
            table.animate(now);
            if !table.is_dirty() {
                continue;
            }
            let text = &mut state.text;
            if let Some(target) = self.window.root.find_mut(&id.tab().container()).and_then(|n| n.find_mut(id.container())) {
                table.render(target, now, |n: &Node| crate::windows::text_width(ui, text, n));
                self.relayout = true;
            }
        }
        if self.relayout {
            crate::windows::autosize(&mut self.window, ui, &mut state.text);
            self.relayout = false;
        }
        self.render_preview(state);
        let slots = [(PREVIEW_SLOT, self.previewer.quads.as_slice())];
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(&mut self.window, &mut state.ui);
        if let Some(info) = self.error_info.as_mut() {
            painter.window(info, &mut state.ui);
        }
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}

impl View {
    fn render_preview(&mut self, state: &mut State) {
        self.previewer.quads.clear();
        let shown = self.active == Some(TabId::Inspection) && matches!(self.inspection.preview, Preview::Furni(_) | Preview::User(_));
        let Some(parent) = self.window.root.find_mut(PREVIEW_PARENT).map(|p| p.rect) else { return };
        let Some(slot) = self.window.root.find_mut(PREVIEW_SLOT) else { return };
        slot.visible = shown;
        if !shown {
            return;
        }
        slot.rect = ui::skin::Rect::new(0, 0, parent.w, parent.h);
        let center = [(parent.w / 2) as f32, (parent.h / 2) as f32];
        let subject = match self.inspection.preview {
            Preview::Furni(id) if id > 0 => Subject::Floor(id),
            Preview::Furni(id) => Subject::Wall(-id),
            Preview::User(index) => {
                let Some(unit) = state.units.get(index) else { return };
                let figure = unit.info.figure.clone();
                match unit.info.kind {
                    proto::messages::UnitKind::Pet => return self.previewer.render(state, Subject::Pet(&figure), center),
                    _ => return self.previewer.render(state, Subject::Avatar(&figure, FULL_BODY), center),
                }
            }
            _ => return,
        };
        self.previewer.render(state, subject, center);
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    pub fn take_room_logs_request(&mut self) -> bool {
        std::mem::take(&mut self.room_logs_requested)
    }
}

enum TableRef<'a> {
    Monitor(&'a mut Table<super::monitor::ErrorRow>),
    List(&'a mut Table<super::overview::VariableRow>),
    Properties(&'a mut Table<super::overview::PropertyRow>),
    Texts(&'a mut Table<super::overview::TextRow>),
    Inspection(&'a mut Table<super::inspection::ValueRow>),
    Chests(&'a mut Table<super::chests::TransactionRow>),
}

macro_rules! each {
    ($self:ident, |$t:ident| $body:expr) => {
        match $self {
            TableRef::Monitor($t) => $body,
            TableRef::List($t) => $body,
            TableRef::Properties($t) => $body,
            TableRef::Texts($t) => $body,
            TableRef::Inspection($t) => $body,
            TableRef::Chests($t) => $body,
        }
    };
}

impl TableRef<'_> {
    fn double_click(&mut self, path: &[String]) -> Option<String> {
        each!(self, |t| t.double_click(path))
    }

    fn type_text(&mut self, text: &str) {
        each!(self, |t| t.type_text(text))
    }

    fn submit(&mut self) -> Option<TableEvent> {
        each!(self, |t| t.submit())
    }

    fn cancel_edit(&mut self) {
        each!(self, |t| t.cancel_edit())
    }

    fn sync_scroll(&mut self, node: &Node) {
        each!(self, |t| t.sync_scroll(node))
    }

    fn animate(&mut self, now: f64) -> bool {
        each!(self, |t| t.animate(now))
    }

    fn is_dirty(&self) -> bool {
        each!(self, |t| t.is_dirty())
    }

    fn render(&mut self, node: &mut Node, now: f64, measure: impl FnMut(&Node) -> i32) {
        each!(self, |t| t.render(node, now, measure))
    }
}

impl View {
    pub fn picker_event(&mut self, env: &mut Env, event: &PickerEvent) {
        if let PickerEvent::Changed(v) = event {
            let v = v.clone();
            with_tab!(self, TabId::Inspection, |n| self.inspection.picker_changed(n, v.as_ref()));
        } else {
            with_tab!(self, TabId::Inspection, |n| self.inspection.refresh_picker(n));
        }
        let texts = |k: &str| env.loc(k);
        self.inspection.var_picker.rebuild_popup(&texts);
    }

    pub fn picker(&mut self) -> &mut crate::modules::game_wired::varpick::VariablePicker {
        &mut self.inspection.var_picker
    }

    pub fn typed_value(&mut self, text: &str) {
        let accepted: String = text.to_string();
        if self.inspection.value != accepted {
            self.inspection.value = accepted;
            with_tab!(self, TabId::Inspection, |n| self.inspection.refresh_picker(n));
        }
    }
}

impl View {
    pub fn preferences_updated(&mut self, env: &mut Env) {
        if self.active == Some(TabId::Settings) {
            with_tab!(self, TabId::Settings, |n| self.settings.update_preferences(env, n));
        }
    }
}

impl View {
    pub fn highlights(&self) -> (crate::scene::holder_highlight::HolderHighlights, Vec<(super::bubbles::Holder, String)>) {
        use super::bubbles::Holder;
        let mut out = crate::scene::holder_highlight::HolderHighlights::default();
        let mut values = Vec::new();
        let mut add = |holder: Holder| match holder {
            Holder::Floor(id) => {
                out.floor.insert(id);
            }
            Holder::Wall(id) => {
                out.wall.insert(id);
            }
            Holder::User(index) => {
                out.users.insert(index);
            }
        };
        for &(target, id, ref value) in &self.overview.highlighted {
            let Some(holder) = Holder::of(target, id) else { continue };
            add(holder);
            if let Some(v) = value {
                values.push((holder, v.clone()));
            }
        }
        for &id in &self.inspection.highlighted {
            if let Some(holder) = Holder::of(crate::modules::game_wired::variables::TARGET_FURNI, id) {
                add(holder);
            }
        }
        (out, values)
    }
}
