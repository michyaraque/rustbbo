use super::super::variables::{Answer, Listener};
use super::WiredMenu;
use super::env::Env;
use crate::host::{Ctx, Event};

impl WiredMenu {
    pub(super) fn request_variables(&mut self, ctx: &mut Ctx, requests: Vec<(Listener, bool)>) {
        let now = ctx.time() * 1000.0;
        for (listener, refresh) in requests {
            match ctx.state.wired_variables.get_all(listener, refresh, 0, now) {
                Answer::Now(list) => {
                    let list = list.to_vec();
                    self.deliver(ctx, &[listener], &list);
                }
                Answer::Later(Some(request)) => crate::modules::game_wired::variables::send(ctx, request),
                Answer::Later(None) => {}
            }
        }
    }

    pub(super) fn deliver(&mut self, ctx: &mut Ctx, listeners: &[Listener], list: &[proto::messages::WiredVariable]) {
        if listeners.contains(&Listener::Editor) {
            ctx.emit(Event::WiredVariablesReady);
        }
        for l in listeners.iter().filter(|l| matches!(l, Listener::Owners | Listener::Holder | Listener::HolderBubble)) {
            self.deliver_secondary(ctx, *l, list);
        }
        let mut env = menu_env!(self, ctx);
        let Some(view) = self.view.as_mut() else { return };
        for l in listeners {
            view.variables(&mut env, *l, list);
        }
        let more = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, more);
    }

    pub(super) fn sync_highlights(&mut self, ctx: &mut Ctx) {
        let (highlights, values) = match self.view.as_ref() {
            Some(view) => view.highlights(),
            None => Default::default(),
        };
        if ctx.state.holder_highlights != highlights {
            ctx.state.holder_highlights = highlights;
        }
        if let Some(boot) = ctx.state.boot.clone() {
            self.bubbles.sync(&boot.content.ui.wired_menu.bubble.root, &values);
        }
    }
}
