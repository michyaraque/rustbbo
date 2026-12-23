//! What the plugins are told and what they leave of it.

use std::borrow::Cow;

use plugins::events::{Event as Heard, EventKind, UserMoved};
use plugins::packets::PacketName;
use proto::messages::{CloseTrading, WiredClickUserResponse};
use proto::wire::Reader;

use super::running::Running;
use super::translate::{self, Translation};
use super::{Plugins, pointing, routes};
use crate::host::{Ctx, Event};
use crate::modules::game_furni::actions::undo_move;

impl Plugins {
    pub(super) fn hears(&self, kind: EventKind) -> bool {
        self.audience.hears(kind)
    }

    pub(super) fn tell(&mut self, ctx: &mut Ctx, event: Heard) -> Heard {
        self.tell_those(ctx, event, |_| true)
    }

    pub(super) fn tell_those(&mut self, ctx: &mut Ctx, mut event: Heard, wants: impl Fn(&Running) -> bool) -> Heard {
        for index in 0..self.running.len() {
            if !self.running[index].hears(event.kind()) || !wants(&self.running[index]) {
                continue;
            }
            let (heard, wishes) = self.running[index].hear(ctx, &event);
            event = heard.unwrap_or(event);
            self.grant(ctx, index, wishes);
            if event.is_cancelled() {
                break;
            }
        }
        event
    }

    pub(super) fn permits(&mut self, ctx: &mut Ctx, event: &mut Event) -> bool {
        for asked in self.pointing.heard(ctx.state, event, &self.audience) {
            let heard = self.tell(ctx, asked.clone());
            if heard.is_cancelled() && pointing::can_stop(&asked) {
                return false;
            }
            pointing::rewrite(event, &asked, &heard);
        }
        true
    }

    pub(super) fn passes(&mut self, ctx: &mut Ctx, translation: Option<&Translation>, body: &mut Cow<[u8]>) -> bool {
        let Some(translation) = translation.filter(|translation| self.hears(translation.kind)) else { return true };
        let Some(event) = (translation.read)(ctx.state, body) else { return true };
        if !translation.kind.can_be_changed() {
            self.happened.push(event);
            return true;
        }
        let heard = self.tell(ctx, event.clone());
        translation.rewrite(&event, &heard, body);
        if heard.is_cancelled() {
            instead(ctx, &heard, body);
        }
        !heard.is_cancelled()
    }

    pub(super) fn passes_named(&mut self, ctx: &mut Ctx, name: Option<PacketName>, body: &mut Cow<[u8]>) -> bool {
        let Some(name) = name else { return true };
        if self.running.iter().any(|plugin| plugin.blocked().any(|blocked| blocked == name)) {
            return false;
        }
        let event = routes::event(name, body);
        let heard = self.tell_those(ctx, event.clone(), |plugin| plugin.packets().contains(&name));
        if let Some(changed) = routes::body(heard.clone()).filter(|_| heard != event && !name.is_fixed()) {
            *body = Cow::Owned(changed);
        }
        !heard.is_cancelled()
    }

    /// Tells what already happened once the client itself knows it.
    pub(super) fn tell_happened(&mut self, ctx: &mut Ctx) {
        let furni = self.happenings.furni(ctx.state);
        let mut happened = std::mem::take(&mut self.happened).into_iter().chain(furni).peekable();
        while let Some(event) = happened.next() {
            let Heard::UserMoved(moved) = event else {
                self.tell(ctx, event);
                continue;
            };
            let mut moves = vec![moved];
            while let Some(Heard::UserMoved(moved)) = happened.next_if(|event| matches!(event, Heard::UserMoved(_))) {
                moves.push(moved);
            }
            self.tell_steps(ctx, &moves);
        }
    }

    pub(super) fn tell_steps(&mut self, ctx: &mut Ctx, moves: &[UserMoved]) {
        for index in 0..self.running.len() {
            if self.running[index].hears(EventKind::UserMoved) {
                let wishes = self.running[index].hear_steps(ctx, moves);
                self.grant(ctx, index, wishes);
            }
        }
    }

    /// Keeps an answer of the hotel for those who asked for it, and says whether the client sees it too.
    pub(super) fn admits_answer(&mut self, ctx: &mut Ctx, answer: &translate::answers::Answer, body: &[u8]) -> bool {
        let Some((about, event)) = (answer.read)(body) else { return true };
        let is_asked = self.answer(ctx, about, &event);
        !(is_asked && answer.opens_window)
    }

    /// Gives an answer of the hotel to the plugins that asked for it.
    pub(super) fn answer(&mut self, ctx: &mut Ctx, about: i32, event: &Heard) -> bool {
        let asked = self.answers.arrived(event.kind(), about, ctx.time());
        for id in &asked {
            let Some(index) = self.index_of(id).filter(|&index| self.running[index].hears(event.kind())) else { continue };
            let (_, wishes) = self.running[index].hear(ctx, event);
            self.grant(ctx, index, wishes);
        }
        !asked.is_empty()
    }

    /// Gives the variables of the wired to those who asked for them, once none is on its way.
    pub(super) fn answer_variables(&mut self, ctx: &mut Ctx) {
        if self.answers.is_waited(EventKind::WiredVariables)
            && let Some(event) = translate::wired::settled(ctx.state)
        {
            self.answer(ctx, translate::answers::MINE, &event);
        }
    }
}

fn instead(ctx: &mut Ctx, heard: &Heard, body: &[u8]) {
    match heard {
        Heard::TradeOpened(_) => ctx.post(&CloseTrading),
        Heard::MoveFurni(moved) => undo_move(ctx.state, moved.furni.id.number),
        Heard::WiredClick(_) => {
            if let Ok(index) = Reader::new(body).int() {
                ctx.emit(Event::WiredUserClickHandled(WiredClickUserResponse { index, open_menu: true, menu: Vec::new() }));
            }
        }
        _ => {}
    }
}
