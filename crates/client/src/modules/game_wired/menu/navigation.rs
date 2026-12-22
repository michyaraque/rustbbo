use super::env::Env;
use super::link::TabId;
use super::view::View;
use super::{MenuLink, WiredMenu};
use crate::host::{Alert, AlertKind, Ctx, Event};

impl WiredMenu {
    fn show(&mut self, ctx: &mut Ctx) {
        let mut env = menu_env!(self, ctx);
        if !Self::enabled(&env) || !env.read {
            return;
        }
        if self.view.is_none() {
            let Some(boot) = env.ctx.state.boot.clone() else { return };
            let layouts = &boot.content.ui.wired_menu;
            self.view = View::new(&layouts.view.root, &boot.content.ui.table.root, &layouts.picker.root, &mut env);
        }
        let Some(view) = self.view.as_mut() else { return };
        view.show(&mut env);
        let listeners = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, listeners);
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx) {
        match self.view.as_ref().is_some_and(View::is_showing) {
            true => self.hide(ctx),
            false => self.show(ctx),
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        let mut env = menu_env!(self, ctx);
        if let Some(v) = self.view.as_mut() {
            v.hide(&mut env);
        }
    }

    pub(super) fn link(&mut self, ctx: &mut Ctx, link: &MenuLink) {
        if *link == MenuLink::SwitchPlayTest {
            let mut p = ctx.state.preferences.wired.clone();
            p.play_test = !self.play_test;
            self.apply_preferences(ctx, p);
            let mut env = menu_env!(self, ctx);
            if let Some(view) = self.view.as_mut() {
                view.preferences_updated(&mut env);
            }
            return;
        }
        {
            let env = menu_env!(self, ctx);
            if !Self::enabled(&env) || !env.read {
                let alert = Alert {
                    kind: AlertKind::Alert,
                    title: "${wiredmenu.invalid_room.title}".into(),
                    summary: "${wiredmenu.invalid_room.desc}".into(),
                };
                ctx.emit(Event::Alert(alert));
                return;
            }
        }
        match link {
            MenuLink::Toggle => self.toggle(ctx),
            MenuLink::SwitchPlayTest => {}
            MenuLink::Open { tab, route } => {
                self.show(ctx);
                let Some(tab) = tab else { return };
                let mut env = menu_env!(self, ctx);
                let Some(view) = self.view.as_mut() else { return };
                let wanted = view.select_tab_key(&mut env, tab);
                if let Some(route) = route.as_ref().filter(|_| wanted.is_some()) {
                    view.route(&mut env, route);
                }
                let listeners = view.take_variable_requests();
                drop(env);
                self.request_variables(ctx, listeners);
            }
            MenuLink::Logs => {
                let showing = self.view.as_ref().is_some_and(View::is_showing);
                if !showing {
                    self.show(ctx);
                    let mut env = menu_env!(self, ctx);
                    if let Some(view) = self.view.as_mut() {
                        view.select_tab(&mut env, TabId::Monitor);
                    }
                }
                if self.logs.view.as_ref().is_some_and(|v| v.is_showing()) {
                    return;
                }
                self.request_room_logs(ctx);
            }
        }
    }

    pub(super) fn permissions(&mut self, ctx: &mut Ctx, can_read: bool) {
        let mut env = menu_env!(self, ctx);
        let Some(view) = self.view.as_mut() else { return };
        match can_read {
            true => view.permissions_updated(&mut env),
            false => {
                view.hide(&mut env);
                self.view = None;
            }
        }
    }
}
