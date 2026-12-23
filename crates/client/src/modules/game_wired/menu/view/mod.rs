macro_rules! with_tab {
    ($self:ident, $tab:expr, |$node:ident| $body:expr) => {{
        let tab = $tab;
        if let Some($node) = crate::modules::game_wired::menu::view::container(&mut $self.window, tab) {
            $body;
            $self.relayout = true;
        }
    }};
}

mod cells;
mod draw;
mod pointer;
mod tabs;
mod updates;

use proto::messages::WiredPreferences;
use ui::layout::Node;
use ui::window::Window;

use self::cells::TableId;
use super::chests::ChestsTab;
use super::inspection::InspectionTab;
use super::link::TabId;
use super::monitor::MonitorTab;
use super::overview::OverviewTab;
use super::preview::Previewer;
use super::settings::SettingsTab;
use super::{Env, set_visible};
use crate::host::ConfirmAction;
use crate::modules::game_wired::variables::Listener;
use crate::modules::game_wired::varpick::PickerEvent;
use crate::windows::dropdown::DropPopup;

pub const PREVIEW_SLOT: &str = "preview_image_bitmap";

const TAB_SELECTOR: &str = "_SELECTOR";

pub type ConfirmText = (ConfirmAction, &'static str, &'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focusing {
    Value(String),
    Picker(String),
    Search,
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
        with_tab!(view, TabId::Inspection, |node| view.inspection.add_search(env, node));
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

    pub fn take_variable_requests(&mut self) -> Vec<(Listener, bool)> {
        std::mem::take(&mut self.requests)
    }

    pub fn take_preferences(&mut self) -> Option<WiredPreferences> {
        self.preferences.take()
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

    pub fn is_inspecting(&self) -> bool {
        self.shown && self.active == Some(TabId::Inspection)
    }

    pub fn searched(&self) -> &str {
        self.inspection.search.text()
    }

    pub fn focus_search(&mut self) {
        with_tab!(self, TabId::Inspection, |node| super::search::show_caret(node));
    }

    pub fn type_search(&mut self, env: &Env, text: &str) {
        with_tab!(self, TabId::Inspection, |node| self.inspection.type_search(env, node, text));
    }

    pub fn typed_value(&mut self, text: &str) {
        let accepted: String = text.to_string();
        if self.inspection.value != accepted {
            self.inspection.value = accepted;
            with_tab!(self, TabId::Inspection, |n| self.inspection.refresh_picker(n));
        }
    }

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
