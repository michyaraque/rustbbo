use proto::messages::UnitKind;

use super::commands::{Completions, commands_like};
use super::incoming::strip_entities;
use super::mode;
use super::typing::Draft;
use super::{Chat, own_unit};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, State};
use crate::modules::game_chat::translate::engine::{Request, Ticket};

const OUTGOING_WAIT_MS: f64 = 3000.0;
const SENT_MEMORY: usize = 8;
pub(super) const COMMAND_PREFIX: char = ':';

pub(super) struct Pending {
    kind: mode::Kind,
    text: String,
    original: String,
    style: i32,
    ticket: Option<Ticket>,
    deadline: f64,
}

/// A line that is said without going through the chat box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speech {
    pub kind: mode::Kind,
    pub text: String,
    pub style: Option<i32>,
}

const STYLES_ENABLED: &str = "custom.chat.styles.enabled";
const NORMAL_STYLE: i32 = 0;

fn chat_style(ctx: &mut Ctx) -> i32 {
    let enabled = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(STYLES_ENABLED)).as_deref() == Some("true");
    if !enabled {
        return NORMAL_STYLE;
    }
    let chat = &mut ctx.state.chat_style;
    if let Some(lent) = chat.lent {
        return lent;
    }
    if let Some(chosen) = chat.chosen.take()
        && chosen != chat.preferred
    {
        chat.preferred = chosen;
        let (style, size) = (chosen, chat.font_mode);
        ctx.send("SetChatStylePreference", |w| {
            w.int(style).int(size);
        });
    }
    ctx.state.chat_style.preferred
}

fn with_modes<T>(ctx: &Ctx, f: impl FnOnce(&mode::Modes) -> T) -> T {
    let text =
        |key: &str, default: &str| ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| default.to_string());
    let (whisper, shout, speak) = (
        text(mode::WHISPER_KEY, mode::WHISPER_DEFAULT),
        text(mode::SHOUT_KEY, mode::SHOUT_DEFAULT),
        text(mode::SPEAK_KEY, mode::SPEAK_DEFAULT),
    );
    f(&mode::Modes { whisper: &whisper, shout: &shout, speak: &speak })
}

pub fn start_whisper(ctx: &mut Ctx, name: &str) {
    let prefix = with_modes(ctx, |m| m.whisper_prefix(name));
    write(ctx, prefix);
    ctx.state.focus = None;
}

pub(super) fn revise_whisper(ctx: &mut Ctx, before: &str) {
    let revised = with_modes(ctx, |m| m.revised(before, &ctx.state.input, selected_peer(ctx.state)));
    if let Some(line) = revised {
        write(ctx, line);
    }
}

pub(super) fn draft(ctx: &Ctx, line: &str) -> Draft {
    with_modes(ctx, |m| m.draft(line))
}

pub(super) fn write(ctx: &mut Ctx, line: String) {
    ctx.state.input_selection = ui::edit::Selection::at(line.chars().count());
    ctx.state.input = line;
}

fn selected_peer(state: &State) -> Option<&str> {
    let Some(Target::Unit(index)) = state.selected else { return None };
    let unit = state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User)?;
    (own_unit(state) != Some(index)).then_some(unit.info.name.as_str())
}

impl Chat {
    pub(super) fn speak_now(&mut self, ctx: &mut Ctx, speech: &Speech) {
        if ctx.state.chat_block.blocked() || speech.text.is_empty() {
            return;
        }
        let style = speech.style.unwrap_or_else(|| chat_style(ctx));
        self.speak(ctx, speech.kind.clone(), &speech.text, &speech.text, style);
    }

    pub(super) fn complete(&mut self, ctx: &mut Ctx, backward: bool) {
        if self.completer.is_showing(&ctx.state.input) {
            if let Some(text) = self.completer.step(backward) {
                write(ctx, text.to_owned());
            }
            return;
        }
        let text = ctx.state.input.clone();
        let choices = commands_like(&text, &ctx.state.added_commands);
        ctx.emit(Event::Completing(Completions { text, choices }));
    }

    pub(super) fn say(&mut self, ctx: &mut Ctx, text: &str, shift: bool, selected: Option<&str>) {
        let out = with_modes(ctx, |m| m.split(text, shift, selected));
        if !out.keep.is_empty() {
            write(ctx, out.keep);
        }
        if out.text.is_empty() {
            return;
        }
        let style = chat_style(ctx);
        let request = match out.text.starts_with(COMMAND_PREFIX) {
            true => Request::Skip,
            false => ctx.state.translation.outgoing(&out.text),
        };
        let now = ctx.time() * 1000.0;
        let original = out.text;
        let (text, ticket, deadline) = match request {
            Request::Pending(ticket) => (original.clone(), Some(ticket), now + OUTGOING_WAIT_MS),
            Request::Ready(translated) => (translated, None, now),
            Request::Skip => (original.clone(), None, now),
        };
        if ticket.is_none() && self.outgoing.is_empty() {
            self.speak(ctx, out.kind, &text, &original, style);
        } else {
            self.outgoing.push_back(Pending { kind: out.kind, text, original, style, ticket, deadline });
        }
        if !std::mem::replace(&mut self.chat_tracked, true) {
            ctx.send("EventLog", |w| {
                w.str("Tutorial").str("interaction").str("avatar.chat").str("").int(0);
            });
        }
    }

    fn speak(&mut self, ctx: &mut Ctx, kind: mode::Kind, text: &str, original: &str, style: i32) {
        if self.sent.len() == SENT_MEMORY {
            self.sent.pop_front();
        }
        self.sent.push_back((text.to_string(), original.to_string()));
        match kind {
            mode::Kind::Whisper(to) => ctx.send("Whisper", |w| {
                w.str(&format!("{to} {text}")).int(style);
            }),
            mode::Kind::Shout => ctx.send("Shout", |w| {
                w.str(text).int(style);
            }),
            mode::Kind::Speak => {
                let tracking = self.tracking;
                self.tracking += 1;
                ctx.state.sent_lines.sent(tracking, ctx.time() * 1000.0);
                ctx.send("Chat", |w| {
                    w.str(text).int(style).int(tracking);
                });
            }
        }
    }

    pub(super) fn flush_outgoing(&mut self, ctx: &mut Ctx) {
        let now = ctx.time() * 1000.0;
        while let Some(front) = self.outgoing.front() {
            let text = match front.ticket.and_then(|t| ctx.state.translation.take(t)) {
                Some(translated) => translated,
                None if now < front.deadline => return,
                None => None,
            };
            let Some(pending) = self.outgoing.pop_front() else { return };
            let text = text.unwrap_or(pending.text);
            self.speak(ctx, pending.kind, &text, &pending.original, pending.style);
        }
    }

    pub(super) fn send_plain(&mut self, ctx: &mut Ctx, text: &str) {
        let tracking = self.tracking;
        self.tracking += 1;
        ctx.state.sent_lines.sent(tracking, ctx.time() * 1000.0);
        let text = strip_entities(text);
        ctx.send("Chat", |w| {
            w.str(&text).int(NORMAL_STYLE).int(tracking);
        });
    }
}
