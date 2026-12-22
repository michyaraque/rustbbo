use super::Chat;
use super::incoming::strip_entities;
use super::mode;
use crate::host::Ctx;
use crate::modules::game_chat::translate::engine::{Request, Ticket};

const OUTGOING_WAIT_MS: f64 = 3000.0;
const SENT_MEMORY: usize = 8;
const COMMAND_PREFIX: char = ':';

pub(super) struct Pending {
    kind: mode::Kind,
    text: String,
    original: String,
    style: i32,
    ticket: Option<Ticket>,
    deadline: f64,
}

const STYLES_ENABLED: &str = "custom.chat.styles.enabled";
const NORMAL_STYLE: i32 = 0;

fn chat_style(ctx: &mut Ctx) -> i32 {
    let enabled = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(STYLES_ENABLED)).as_deref() == Some("true");
    if !enabled {
        return NORMAL_STYLE;
    }
    let chat = &mut ctx.state.chat_style;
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
    ctx.state.input = with_modes(ctx, |m| m.whisper_prefix(name));
    ctx.state.input_selection = ui::edit::Selection::at(ctx.state.input.chars().count());
    ctx.state.focus = None;
}

impl Chat {
    pub(super) fn say(&mut self, ctx: &mut Ctx, text: &str, shift: bool) {
        let style = chat_style(ctx);
        let out = with_modes(ctx, |m| m.split(text, shift));
        ctx.state.input = out.keep;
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
