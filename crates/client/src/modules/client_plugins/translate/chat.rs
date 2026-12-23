use plugins::bubbles::{Speaker, Voice};
use plugins::color::Color;
use plugins::events::{Blocked, Event, EventKind, Line, Speech, Typing};
use proto::messages::{Chat, FloodControl, UnitKind};
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::chat::dress::LineDress;
use crate::host::State;
use crate::modules::client_plugins::bubbles::{bubble, style};
use crate::modules::client_plugins::people::user_of;
use crate::modules::game_avatar::own_unit;

const UNTRACKED: i32 = -1;

pub const RECEIVED: &[Translation] = &[Translation::told("FloodControl", EventKind::ChatBlocked, read_block)];

pub const SENT: &[Translation] = &[
    Translation::told("StartTyping", EventKind::Typing, |_, _| Some(Typing::new(true).into())),
    Translation::told("CancelTyping", EventKind::Typing, |_, _| Some(Typing::new(false).into())),
];

fn read_block(_: &State, body: &[u8]) -> Option<Event> {
    let flood = FloodControl::parse(&mut Reader::new(body)).ok()?;
    Some(Blocked { seconds: u32::try_from(flood.seconds).unwrap_or_default() }.into())
}

pub fn voice(message: &str) -> Option<Voice> {
    Some(match message {
        "Chat" => Voice::Say,
        "Shout" => Voice::Shout,
        "Whisper" => Voice::Whisper,
        _ => return None,
    })
}

pub fn speaker(kind: UnitKind) -> Speaker {
    match kind {
        UnitKind::User => Speaker::User,
        UnitKind::Pet => Speaker::Pet,
        UnitKind::Bot | UnitKind::RentableBot | UnitKind::Unknown(_) => Speaker::Bot,
    }
}

/// Who says a line that has just arrived.
pub fn speaker_of(state: &State, body: &[u8]) -> Option<(Speaker, String)> {
    let index = Reader::new(body).int().ok()?;
    let info = &state.units.get(index)?.info;
    Some((speaker(info.kind), info.name.clone()))
}

pub fn read_line(state: &State, voice: Voice, body: &[u8]) -> Option<Line> {
    let chat = Chat::parse(&mut Reader::new(body)).ok()?;
    let info = state.units.get(chat.index).map(|unit| &unit.info);
    Some(Line::new(
        user_of(state, chat.index),
        info.map(|info| info.name.clone()).unwrap_or_default(),
        info.map_or(Speaker::Bot, |info| speaker(info.kind)),
        own_unit(state) == Some(chat.index),
        chat.text,
        voice,
        bubble(chat.style),
        None,
        None,
        false,
    ))
}

/// Writes a line with its changes and keeps the rest of the message as it came.
pub fn write_line(body: &[u8], before: &Line, after: &Line) -> Option<Vec<u8>> {
    if (&before.text, before.bubble) == (&after.text, after.bubble) {
        return None;
    }
    let mut r = Reader::new(body);
    let chat = Chat::parse(&mut r).ok()?;
    let style = if before.bubble == after.bubble { chat.style } else { style(after.bubble) };
    let rest = r.rest();
    Some(body_of(|w| {
        w.int(chat.index).str(&after.text).int(chat.gesture).int(style).raw(rest);
    }))
}

pub fn dress(line: &Line) -> LineDress {
    LineDress {
        text_color: line.text_color.map(Color::number),
        bubble_color: line.bubble_color.map(Color::number),
        only_history: line.only_history,
    }
}

/// What is about to be said, unless the client itself says it to the room to get something done.
pub fn read_speech(voice: Voice, body: &[u8]) -> Option<Speech> {
    let mut r = Reader::new(body);
    let (text, style) = (r.string().ok()?, r.int().ok()?);
    if voice == Voice::Say && r.int().ok() == Some(UNTRACKED) {
        return None;
    }
    let (to, text) = match voice {
        Voice::Whisper => text.split_once(' ').map(|(to, text)| (to.to_owned(), text.to_owned())).unwrap_or_default(),
        _ => (String::new(), text),
    };
    Some(Speech::new(text, voice, to, bubble(style)))
}

/// The message and the body of something that is said, taking from the first one what did not change.
pub fn write_speech(body: &[u8], before: &Speech, after: &Speech) -> Option<(&'static str, Vec<u8>)> {
    let mut r = Reader::new(body);
    r.str().ok()?;
    let sent = r.int().ok()?;
    let style = if before.bubble == after.bubble { sent } else { style(after.bubble) };
    let tracking = r.int().unwrap_or_default();
    Some(match after.voice {
        Voice::Whisper => (
            "Whisper",
            body_of(|w| {
                w.str(&format!("{} {}", after.to, after.text)).int(style);
            }),
        ),
        Voice::Shout => (
            "Shout",
            body_of(|w| {
                w.str(&after.text).int(style);
            }),
        ),
        _ => (
            "Chat",
            body_of(|w| {
                w.str(&after.text).int(style).int(tracking);
            }),
        ),
    })
}

#[cfg(test)]
mod tests {
    use plugins::bubbles::Bubble;

    use super::*;

    fn line(text: &str, bubble: Bubble) -> Line {
        Line::new(None, "Pip".into(), Speaker::User, false, text.into(), Voice::Say, bubble, None, None, false)
    }

    fn body(text: &str, style: i32) -> Vec<u8> {
        body_of(|w| {
            w.int(7).str(text).int(2).int(style).int(9);
        })
    }

    #[test]
    fn a_changed_line_keeps_the_rest_of_the_message() {
        let (before, sent) = (line("hola", Bubble::Normal), body("hola", 5000));
        assert_eq!(write_line(&sent, &before, &line("adios", Bubble::Normal)), Some(body("adios", 5000)));
        assert_eq!(write_line(&sent, &before, &line("hola", Bubble::Hearts)), Some(body("hola", 16)));
        assert_eq!(write_line(&sent, &before, &before.clone()), None);
    }

    #[test]
    fn what_is_said_can_change_its_voice() {
        let said = body_of(|w| {
            w.str("hola").int(3).int(12);
        });
        let before = read_speech(Voice::Say, &said).expect("a line");
        assert_eq!((before.text.as_str(), before.bubble), ("hola", Bubble::Red));
        let mut after = before.clone();
        (after.voice, after.to) = (Voice::Whisper, "Pip".into());
        let whispered = body_of(|w| {
            w.str("Pip hola").int(3);
        });
        assert_eq!(write_speech(&said, &before, &after), Some(("Whisper", whispered.clone())));
        let heard = read_speech(Voice::Whisper, &whispered).expect("a whisper");
        assert_eq!((heard.to.as_str(), heard.text.as_str()), ("Pip", "hola"));
    }

    #[test]
    fn what_the_client_asks_the_room_is_not_something_you_say() {
        let asked = body_of(|w| {
            w.str(":pickall").int(0).int(UNTRACKED);
        });
        assert_eq!(read_speech(Voice::Say, &asked), None);
    }
}
