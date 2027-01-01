use std::borrow::Cow;

use plugins::actions::Argument;
use plugins::events::{Cancel, EnterRoom, Event as Heard, EventKind, PhotoTaken};
use plugins::room::Held;

use super::Plugins;
use super::entrance::ENTER;
use super::places::{self, Trigger};
use super::pointing::{self, Typing};
use super::{records, strides, translate};
use crate::chat::dress::LineDress;
use crate::host::{Ctx, Event};
use crate::modules::game_chat;
use crate::modules::game_sound::MusicEvent;

impl Plugins {
    pub(super) fn admit_event(&mut self, ctx: &mut Ctx, event: &mut Event) -> bool {
        match event {
            Event::KeyChord { key, mods, shift } => {
                let held = Held { ctrl: mods.ctrl, alt: mods.alt, shift: *shift };
                let typing = pointing::typing(*key, held);
                let shortcut = places::shortcut(*key, *mods, *shift);
                if self.manager.is_binding() {
                    self.bind(ctx, *key, shortcut.filter(|_| typing != Typing::Edits));
                    return false;
                }
                let shortcut = shortcut.filter(|_| pointing::is_free(ctx.state, typing));
                let is_taken = shortcut.is_some_and(|shortcut| self.press_over_a_window(ctx, shortcut) || self.press(ctx, shortcut));
                !is_taken && self.permits(ctx, event)
            }
            Event::Text { line, .. } => !self.takes_line(ctx, line),
            &mut Event::Click { x, y } if self.takes_click(ctx, x, y) => false,
            Event::LocalChat(_) => {
                ctx.state.chat_dress.line = LineDress::default();
                true
            }
            Event::Completing(options) => self.complete(ctx, options),
            Event::FriendOnline { id, online } => {
                self.friend_moved(ctx, *id, *online);
                true
            }
            Event::Notify(notification) => self.admits_notification(ctx, notification),
            Event::Sound(request) => self.admits_sound(ctx, request),
            Event::Music(MusicEvent::SongStarted { song_id }) => {
                self.song_started(ctx, *song_id);
                true
            }
            Event::PhotoTaken { photos, is_full } => {
                if self.hears(EventKind::PhotoTaken) {
                    self.happened.push(PhotoTaken { photos: *photos as u32, is_full: *is_full }.into());
                }
                true
            }
            Event::RoomSessionStarted { room_id } if self.hears(EventKind::EnterRoom) => {
                let Heard::EnterRoom(decision) = self.tell(ctx, EnterRoom::new(*room_id).into()) else { return true };
                self.entrance.decide(*room_id, decision.clone());
                *room_id = decision.id;
                !decision.is_cancelled()
            }
            _ => self.permits(ctx, event) && self.lets_open(ctx, event),
        }
    }

    fn takes_line(&mut self, ctx: &mut Ctx, line: &str) -> bool {
        if self.takes_command(ctx, line) {
            return true;
        }
        let said = game_chat::split(ctx, line, false);
        let is_taken = said.text != line && self.takes_command(ctx, &said.text);
        if is_taken && !said.keep.is_empty() {
            game_chat::write(ctx, said.keep);
        }
        is_taken
    }

    fn takes_command(&mut self, ctx: &mut Ctx, line: &str) -> bool {
        let Some((command, words)) = places::command(line) else { return false };
        self.workbench.takes(ctx, line) || self.trigger(ctx, &Trigger::Command(command), &Argument::Words(words))
    }

    pub(super) fn admit_packet(&mut self, ctx: &mut Ctx, name: &str, body: &mut Cow<[u8]>) -> bool {
        self.tell_happened(ctx);
        self.scenery.received(name);
        ctx.state.chat_dress.line = LineDress::default();
        if !self.passes_named(ctx, self.routes.received(name), body) {
            return false;
        }
        if let Some(voice) = translate::chat::voice(name) {
            return self.admits_line(ctx, voice, body);
        }
        if name == translate::people::USERS && self.hears(EventKind::UserEntered) {
            self.happened.extend(translate::people::arrivals(ctx.state, body));
        }
        if let Some(answer) = translate::answers::answer(name).filter(|answer| self.answers.is_waited(answer.kind)) {
            return self.admits_answer(ctx, answer, body);
        }
        if self.answers.is_any_waited() || records::market::is_in_line(name) {
            let answer = translate::wired::answer(ctx.state, name, body);
            let answer = answer.or_else(|| self.records.borrow_mut().answer(ctx.state, name, body));
            if let Some((about, event)) = answer
                && self.answer(ctx, about, &event)
                && !matches!(event.kind(), EventKind::DailyTasks | EventKind::WiredValues | EventKind::WiredLoad | EventKind::WiredErrors | EventKind::Collections)
            {
                return false;
            }
        }
        if !self.passes(ctx, translate::received(name), body) {
            return false;
        }
        strides::follow(ctx.state, name, body, &mut self.happened, &self.audience);
        translate::wired::follow(ctx.state, name, body, &mut self.happened, &self.audience);
        self.happenings.received(ctx.state, name, body, &self.audience);
        self.records.borrow_mut().hear(ctx.state, name, body, &mut self.happened);
        true
    }

    pub(super) fn admit_message(&mut self, ctx: &mut Ctx, name: &'static str, body: &mut Cow<[u8]>) -> bool {
        if !self.passes_named(ctx, self.routes.sent(name), body) {
            return false;
        }
        if name == ENTER
            && let Some(decision) = self.entrance.decision(body)
        {
            if let Some(changed) = translate::room::write_entry(body, &decision.clone().into()) {
                *body = Cow::Owned(changed);
            }
            return !decision.is_cancelled();
        }
        if let Some(voice) = translate::chat::voice(name) {
            return self.admits_speech(ctx, voice, body);
        }
        let is_admitted = self.passes(ctx, translate::sent(name), body);
        if is_admitted {
            self.records.borrow_mut().sent(name, body);
        }
        is_admitted
    }
}
