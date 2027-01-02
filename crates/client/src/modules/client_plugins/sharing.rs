use plugins::api::Talk;
use plugins::message::Output;
use plugins::tools::Told;

use super::running::tooling::Used;
use super::{Plugins, manager, shared};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};

pub struct ShareAsk {
    pub id: u32,
    pub plugin: String,
    pub talk: Talk,
    pub current: String,
    pub pending: Vec<String>,
}

impl Plugins {
    pub(super) fn share_talk(&mut self, ctx: &mut Ctx, index: usize, talk: Talk) {
        let Some(plugin) = self.running.get(index).map(|running| running.about().id.clone()) else { return };
        let mut pending: Vec<String> = shared::owners(&ctx.state.shared_tools, &plugin)
            .into_iter()
            .filter(|owner| !ctx.state.assistant.allows_share(&plugin, owner) && self.index_of(owner).is_some())
            .collect();
        let Some(current) = pending.first().cloned() else {
            self.start_shared_talk(ctx, &plugin, talk);
            return;
        };
        pending.remove(0);
        let id = self.share_ids;
        self.share_ids = self.share_ids.wrapping_add(1);
        self.shares.push(ShareAsk { id, plugin, talk, current: current.clone(), pending });
        self.show_share(ctx, id, &current);
    }

    fn show_share(&mut self, ctx: &mut Ctx, id: u32, owner: &str) {
        let Some(pos) = self.shares.iter().position(|ask| ask.id == id) else { return };
        let (plugin, current) = (self.shares[pos].plugin.clone(), owner.to_owned());
        let from =
            self.running.iter().find(|running| running.about().id == plugin).map(|running| manager::name_of(ctx.state, running.about()));
        let to =
            self.running.iter().find(|running| running.about().id == current).map(|running| manager::name_of(ctx.state, running.about()));
        if from.is_none() {
            self.skip_share(ctx, pos, true);
            return;
        }
        let (Some(from), Some(to)) = (from, to) else {
            self.skip_share(ctx, pos, false);
            return;
        };
        let title = crate::assistant::texts::of(ctx.state).title.to_owned();
        let summary = format!("{from} wants to use the tools that {to} shares with other plugins. Allow it?");
        ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(ConfirmAction::ShareTools(id)), title, summary }));
    }

    fn skip_share(&mut self, ctx: &mut Ctx, pos: usize, drop_all: bool) {
        let mut ask = self.shares.remove(pos);
        if drop_all {
            return;
        }
        if let Some(next) = ask.pending.first().cloned() {
            ask.pending.remove(0);
            let id = ask.id;
            ask.current = next.clone();
            self.shares.push(ask);
            self.show_share(ctx, id, &next);
        } else {
            self.start_shared_talk(ctx, &ask.plugin, ask.talk);
        }
    }

    pub(super) fn answer_share(&mut self, ctx: &mut Ctx, id: u32, allowed: bool) {
        let Some(pos) = self.shares.iter().position(|ask| ask.id == id) else { return };
        let ask = self.shares.remove(pos);
        if allowed {
            ctx.state.assistant.allow_share(&ask.plugin, &ask.current);
            if let Some(index) = self.index_of(&ask.plugin) {
                self.running[index].forget_talk(&ask.talk.name);
            }
        }
        if let Some(next) = ask.pending.first().cloned() {
            let mut ask = ask;
            ask.pending.remove(0);
            let id = ask.id;
            ask.current = next.clone();
            self.shares.push(ask);
            self.show_share(ctx, id, &next);
        } else {
            self.start_shared_talk(ctx, &ask.plugin, ask.talk);
        }
    }

    pub(super) fn start_shared_talk(&mut self, ctx: &mut Ctx, plugin: &str, mut talk: Talk) {
        let Some(index) = self.index_of(plugin) else { return };
        if !self.running[index].is_well() {
            return;
        }
        shared::attach(&mut talk, plugin, &ctx.state.shared_tools, |owner| ctx.state.assistant.allows_share(plugin, owner));
        self.running[index].say_talk(ctx, &talk);
    }

    pub(super) fn advance_shared(&mut self, ctx: &mut Ctx, now: f64) {
        for caller in 0..self.running.len() {
            let Some(call) = self.running[caller].take_shared() else { continue };
            let caller_id = self.running[caller].about().id.clone();
            let Some(owner) = self.index_of(&call.owner) else {
                let output = Some(Box::new(Output::Told(Told::Wrong(format!("the plugin {} is not running", call.owner)))));
                let wishes = self.running[caller].finish_shared(ctx, call.wanted, output, now);
                self.grant(ctx, caller, wishes);
                continue;
            };
            if owner == caller || !self.running[owner].is_well() {
                let output = Some(Box::new(Output::Told(Told::Wrong("that plugin cannot use its own shared tool".to_owned()))));
                let wishes = self.running[caller].finish_shared(ctx, call.wanted, output, now);
                self.grant(ctx, caller, wishes);
                continue;
            }
            let (used, owner_wishes) = {
                let owner_running = if owner < caller {
                    let (left, _) = self.running.split_at_mut(caller);
                    &mut left[owner]
                } else {
                    let (_, right) = self.running.split_at_mut(owner);
                    &mut right[0]
                };
                owner_running.use_shared_tool(ctx, &call.wanted, &caller_id, &call.tool)
            };
            self.grant(ctx, owner, owner_wishes);
            match used {
                Used::NotYet => self.running[caller].keep_shared(call),
                Used::Done(output) => {
                    let wishes = self.running[caller].finish_shared(ctx, call.wanted, output, now);
                    self.grant(ctx, caller, wishes);
                }
            }
        }
    }
}
