use avatar::figure::parse_figure;
use glam::DVec3;
use proto::messages::Chat as ChatMessage;

use super::bubble;
use super::commands::{self, Command};
use super::translated::Translated;
use super::arena::{PLAYER_INDEX, arena_style};
use super::{Chat, Line, own_unit};
use crate::chat::dress::LineDress;
use crate::host::Ctx;
use crate::modules::game_chat::translate::engine::Request;
use crate::modules::game_snowwar::ArenaChat;

const HISTORY: usize = 64;
const INCOMING_WAIT_MS: f64 = 400.0;

pub(super) struct Incoming {
    pub(super) index: i32,
    pub(super) text: Translated,
    pub(super) kind: &'static str,
    pub(super) style: i32,
    pub(super) timestamp: f64,
    pub(super) location: Option<DVec3>,
    pub(super) deadline: Option<f64>,
    pub(super) speaker: Option<Speaker>,
    pub(super) dress: LineDress,
}

pub(super) struct Speaker {
    pub(super) name: String,
    pub(super) figure: bubble::Likeness,
    pub(super) offset_x: f64,
    pub(super) color: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Room,
    System,
    Client,
}

pub(super) fn strip_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 2..];
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && tail.as_bytes().get(digits) == Some(&b';') {
            rest = &tail[digits + 1..];
        } else {
            out.push_str("&#");
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

impl Chat {
    pub(super) fn hear_player(&mut self, chat: &ArenaChat, now: f64) {
        self.same_time = if now == self.last_chat_ms { self.same_time + 1 } else { 0 };
        self.last_chat_ms = now;
        self.incoming.push_back(Incoming {
            index: PLAYER_INDEX,
            text: Translated::new(chat.message.clone()),
            kind: "chat",
            style: arena_style(chat),
            timestamp: now + f64::from(self.same_time),
            location: None,
            deadline: None,
            speaker: Some(Speaker {
                name: chat.name.clone(),
                figure: bubble::Likeness::Person(parse_figure(&chat.figure)),
                offset_x: f64::from(chat.offset_x),
                color: chat.color,
            }),
            dress: LineDress::default(),
        });
    }

    pub(super) fn enter(&mut self, ctx: &mut Ctx, text: &str, shift: bool) {
        let caller = commands::caller(ctx);
        let command = commands::parse(text, &caller);
        let named = commands::named(text, &caller);
        let text = named.as_deref().unwrap_or(text);
        let is_said = matches!(command, None | Some(Command::ExpressThenChat(_)));
        if command == Some(Command::Special(commands::Special::EjectAll)) {
            self.eject_all = text.to_owned();
        }
        if let Some(command) = command {
            commands::run(ctx, command);
        }
        if is_said {
            self.say(ctx, text, shift, caller.selected.as_deref());
        }
    }

    pub(super) fn hear(&mut self, ctx: &mut Ctx, m: ChatMessage, kind: &'static str, origin: Origin) {
        if crate::modules::game_infostand::is_blocked(ctx.state, m.index) {
            return;
        }
        if ctx.state.chat_dress.line.only_history {
            return;
        }
        log::info!("[{kind}] #{}: {}", m.index, m.text);
        if self.lines.len() == HISTORY {
            self.lines.pop_front();
        }
        let now = ctx.time() * 1000.0;
        self.same_time = if now == self.last_chat_ms { self.same_time + 1 } else { 0 };
        self.last_chat_ms = now;
        let location = ctx.state.units.get(m.index).map(|u| u.motion.position());
        let echo = (origin != Origin::Client && own_unit(ctx.state) == Some(m.index))
            .then(|| self.sent.iter().find(|(sent, _)| *sent == m.text))
            .flatten();
        let spoken = origin == Origin::Room && echo.is_none();
        let mut text = match echo {
            Some((sent, original)) => {
                let mut text = Translated::new(original.clone());
                text.resolve(sent.clone());
                text
            }
            None => Translated::new(m.text.clone()),
        };
        let deadline = match spoken.then(|| ctx.state.translation.incoming(&m.text)) {
            Some(Request::Ready(translated)) => {
                text.resolve(translated);
                None
            }
            Some(Request::Pending(ticket)) => {
                text.wait(ticket);
                Some(now + INCOMING_WAIT_MS)
            }
            _ => None,
        };
        self.incoming.push_back(Incoming {
            index: m.index,
            text,
            kind,
            style: m.style,
            timestamp: now + self.same_time as f64,
            location,
            deadline,
            speaker: None,
            dress: ctx.state.chat_dress.line,
        });
        self.lines.push_back(Line { index: m.index, text: m.text, kind, style: m.style, at: ctx.time() });
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_entities_are_removed_from_plain_chat() {
        assert_eq!(strip_entities("Biscuit &#9829;sit&#;"), "Biscuit sit&#;");
        assert_eq!(strip_entities("a&#12"), "a&#12");
    }
}
