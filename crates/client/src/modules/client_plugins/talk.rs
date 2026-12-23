use std::borrow::Cow;

use plugins::bubbles::Voice;
use plugins::events::{Completion, Event as Heard, EventKind, Written};

use super::Plugins;
use super::translate::chat;
use crate::chat::dress::LineDress;
use crate::host::Ctx;
use crate::modules::game_chat::commands::Completions;

impl Plugins {
    pub(super) fn admits_line(&mut self, ctx: &mut Ctx, voice: Voice, body: &mut Cow<[u8]>) -> bool {
        let is_quiet = self.running.iter().any(|plugin| plugin.chat.quiets_somebody())
            && chat::speaker_of(ctx.state, body)
                .is_some_and(|(speaker, name)| self.running.iter().any(|plugin| plugin.chat.quiets(speaker, &name)));
        let mut dress = LineDress { only_history: is_quiet, ..LineDress::default() };
        if self.hears(EventKind::Chat)
            && let Some(before) = chat::read_line(ctx.state, voice, body)
        {
            let heard = self.tell(ctx, before.clone().into());
            if heard.is_cancelled() {
                return false;
            }
            let Heard::Chat(after) = heard else { return true };
            if let Some(changed) = chat::write_line(body, &before, &after) {
                *body = Cow::Owned(changed);
            }
            let told = chat::dress(&after);
            dress = LineDress { only_history: is_quiet || told.only_history, ..told };
        }
        ctx.state.chat_dress.line = dress;
        true
    }

    pub(super) fn admits_speech(&mut self, ctx: &mut Ctx, voice: Voice, body: &mut Cow<[u8]>) -> bool {
        if !self.hears(EventKind::Speak) {
            return true;
        }
        let Some(before) = chat::read_speech(voice, body) else { return true };
        let heard = self.tell(ctx, before.clone().into());
        if heard.is_cancelled() {
            return false;
        }
        let Heard::Speak(after) = heard else { return true };
        if before == after {
            return true;
        }
        let Some((name, changed)) = chat::write_speech(body, &before, &after) else { return true };
        if before.voice == after.voice {
            *body = Cow::Owned(changed);
            return true;
        }
        ctx.send(name, |w| w.raw(&changed));
        false
    }

    pub(super) fn complete(&mut self, ctx: &mut Ctx, options: &mut Completions) -> bool {
        if !self.hears(EventKind::Complete) {
            return true;
        }
        let heard = self.tell(ctx, Completion::new(options.text.clone(), options.choices.clone()).into());
        let is_admitted = !heard.is_cancelled();
        if let Heard::Complete(completion) = heard {
            options.choices = completion.options;
        }
        is_admitted
    }

    pub(super) fn follow_writing(&mut self, ctx: &mut Ctx) {
        if self.hears(EventKind::ChatWritten) && self.written != ctx.state.input {
            self.written.clone_from(&ctx.state.input);
            self.tell(ctx, Written { text: self.written.clone() }.into());
        }
    }
}
