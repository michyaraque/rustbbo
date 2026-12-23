use proto::messages::{
    VariableHolders, WiredErrorData, WiredObjectInspection, WiredRoomSettings, WiredRoomStats, WiredTransactionLogList, WiredVariable,
};

use super::super::inspection::InspectionAction;
use super::super::link::TabId;
use super::super::overview::OverviewAction;
use super::super::{Env, NOTIFICATION_ICON, notify};
use super::{View, index};
use crate::modules::game_wired::variables::Listener;

impl View {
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
                with_tab!(self, TabId::Inspection, |n| self.inspection.open_create_bubble(
                    n,
                    list,
                    room,
                    &env.ctx.state.wired_variable_history
                ))
            }
            Listener::Owners | Listener::Holder | Listener::HolderBubble | Listener::Editor | Listener::Reader => {}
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

    pub fn preferences_updated(&mut self, env: &mut Env) {
        if self.active == Some(TabId::Settings) {
            with_tab!(self, TabId::Settings, |n| self.settings.update_preferences(env, n));
        }
    }
}
