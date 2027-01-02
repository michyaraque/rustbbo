use plugins::actions::{Argument, Replies};
use plugins::keys::Shortcut;

use super::desk::Wish;
use super::manager::{Claim, is_of_the_client};
use super::places::Trigger;
use super::running::{Cause, Running};
use super::{MOST_WISHES, Plugins, SURPRISE, manager, reach};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};

const MOST_WAITED: usize = 1000;

impl Plugins {
    pub(super) fn act(&mut self, ctx: &mut Ctx, index: usize, action: usize, given: Argument) {
        self.act_by(ctx, index, action, given, Cause::Player);
    }

    pub(super) fn act_by(&mut self, ctx: &mut Ctx, index: usize, action: usize, given: Argument, cause: Cause) {
        if self.running[index].is_view(action) {
            return self.toggle(ctx, index, action, given);
        }
        self.run(ctx, index, action, (given, Replies::default()), cause);
    }

    pub(super) fn run(&mut self, ctx: &mut Ctx, index: usize, action: usize, given: (Argument, Replies), cause: Cause) {
        let (question, wishes) = self.running[index].act(ctx, action, given, cause);
        if let Some((question, purpose)) = question {
            self.ask(ctx, index, question, String::new(), purpose);
        }
        if cause == Cause::Player && self.chooses_words(index) {
            ctx.state.text.words.renew();
        }
        self.grant(ctx, index, wishes);
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, shortcut: Shortcut) -> bool {
        let claims = self.running.iter().filter_map(|plugin| Some((plugin.claim(shortcut)?, plugin.about().id.clone())));
        let mut claims: Vec<(Claim, String)> = claims.collect();
        if claims.is_empty() {
            return false;
        }
        if is_of_the_client(&ctx.state.options.shortcuts, shortcut) {
            claims.push((Claim::Client, String::new()));
        }
        claims.sort();
        for (claim, id) in claims {
            if claim == Claim::Client {
                return false;
            }
            let Some(index) = self.index_of(&id) else { continue };
            let mut is_taken = false;
            for (action, place) in self.running[index].triggered(&Trigger::Key(shortcut)) {
                if place.is_none_or(|place| self.running[index].offer(ctx, action, place, Argument::Nothing).is_shown) {
                    self.act(ctx, index, action, Argument::Nothing);
                    is_taken = true;
                }
            }
            if is_taken {
                return true;
            }
        }
        false
    }

    pub(super) fn trigger(&mut self, ctx: &mut Ctx, trigger: &Trigger, given: &Argument) -> bool {
        let own = |(index, plugin): (usize, &Running)| {
            plugin.triggered(trigger).into_iter().map(move |(action, place)| (index, action, place)).collect::<Vec<_>>()
        };
        if matches!(trigger, Trigger::Command(command) if command == reach::OWN) {
            return false;
        }
        let found: Vec<(usize, usize, Option<usize>)> = self.running.iter().enumerate().flat_map(own).collect();
        for &(index, action, place) in &found {
            if place.is_none_or(|place| self.running[index].offer(ctx, action, place, given.clone()).is_shown) {
                self.act(ctx, index, action, given.clone());
            }
        }
        !found.is_empty()
    }

    pub(super) fn grant(&mut self, ctx: &mut Ctx, index: usize, wishes: Vec<Wish>) {
        let (waits, others): (Vec<Wish>, Vec<Wish>) = wishes.into_iter().partition(|wish| matches!(wish, Wish::Wait { .. }));
        for wish in others.into_iter().take(MOST_WISHES).chain(waits) {
            match wish {
                Wish::Show { .. } | Wish::Close(_) | Wish::Theme(_) | Wish::Confirm { .. } | Wish::Ask { .. } => {
                    self.fulfil(ctx, index, wish)
                }
                Wish::Listen => self.listen(ctx),
                Wish::Visit { address } => {
                    let who = manager::name_of(ctx.state, self.running[index].about());
                    self.visit(ctx, &who, address);
                }
                Wish::Share { talk } => self.share_talk(ctx, index, *talk),
                Wish::Chat(change) => {
                    self.running[index].chat.apply(change);
                    self.settle(ctx);
                }
                Wish::FriendBar(tabs) => self.arrange_friend_bar(ctx, index, tabs),
                Wish::Variable(change) => self.change_variable(ctx, index, change),
                Wish::Untold(kind) => self.untold.push(kind),
                Wish::Wait { kind, about } => {
                    let id = &self.running[index].about().id;
                    if self.answers.count(id) < MOST_WAITED {
                        self.answers.wait(id, kind, about, ctx.time());
                    }
                }
            }
        }
        self.put_away(ctx, index);
        self.interface.outdate();
    }

    pub(super) fn visit(&mut self, ctx: &mut Ctx, who: &str, address: String) {
        if self.visit.is_some() {
            return;
        }
        let texts = manager::texts(ctx.state);
        let summary = format!("{address}\n\n{}", texts.leaving.replace("%name%", who));
        let kind = AlertKind::ConfirmLabelled { action: ConfirmAction::VisitPage, ok: texts.leave.into(), cancel: Some(texts.cancel.into()) };
        ctx.emit(Event::Alert(Alert { kind, title: texts.ask_leave.into(), summary }));
        self.visit = Some((address, ctx.time() + SURPRISE));
    }
}
