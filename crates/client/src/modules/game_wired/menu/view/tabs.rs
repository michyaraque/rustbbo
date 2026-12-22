use ui::skin::State as SkinState;

use super::super::link::{Route, TabId};
use super::super::{Env, set_caption, set_visible};
use super::{View, index};
use crate::modules::game_wired::variables::Listener;

const FRAME: &str = "wiredmenu_frame";
const LOADING: &str = "loading_view";

impl View {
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

    pub(super) fn update_loading(&mut self, env: &mut Env, tab: TabId) {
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
}
