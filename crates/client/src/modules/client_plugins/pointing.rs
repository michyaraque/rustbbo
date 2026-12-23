use plugins::events::{
    Click, DoubleClick, Event as Heard, EventKind, Hover, KeyPress, KeyRelease, Mirror, PlaceFurni, RightClick, RoomShowStart, UseFurni,
    ZoomChange,
};
use plugins::keys::Key;
use plugins::objects::Tile;
use plugins::room::{Direction, Held, Target};

use super::audience::Audience;
use super::desk::things::{Under, class_of, furni_id, furni_of, held, target_of, tile_at, under};
use super::desk::{level_of, show_of, zoom_of};
use crate::engine::keybinds;
use crate::host::{Event, MAX_ROOM_LEVEL, Placement, State};
use crate::scene::placement::floor_ghost;

const EDITS: [char; 6] = ['a', 'c', 'v', 'x', 'y', 'z'];

pub fn is_writing(state: &State) -> bool {
    state.focus.is_some() || !state.input.is_empty()
}

pub fn key_of(key: keybinds::Key) -> Option<Key> {
    use keybinds::Key as Pressed;
    Some(match key {
        Pressed::Escape => Key::Escape,
        Pressed::Enter => Key::Enter,
        Pressed::Tab => Key::Tab,
        Pressed::Erase => Key::Backspace,
        Pressed::Delete => Key::Delete,
        Pressed::Insert => Key::Insert,
        Pressed::Space | Pressed::Char(' ') => Key::Space,
        Pressed::Home => Key::Home,
        Pressed::End => Key::End,
        Pressed::PageUp => Key::PageUp,
        Pressed::PageDown => Key::PageDown,
        Pressed::Up => Key::Up,
        Pressed::Down => Key::Down,
        Pressed::Left => Key::Left,
        Pressed::Right => Key::Right,
        Pressed::Ctrl => Key::Ctrl,
        Pressed::Alt => Key::Alt,
        Pressed::Shift => Key::Shift,
        Pressed::Char('+') => Key::Plus,
        Pressed::Char('-') => Key::Minus,
        Pressed::Char(',') => Key::Comma,
        Pressed::Char('.') => Key::Period,
        Pressed::Function(number) => named(&format!("F{number}"))?,
        Pressed::Char(digit) if digit.is_ascii_digit() => named(&format!("Digit{digit}"))?,
        Pressed::Char(letter) => named(letter.to_ascii_uppercase().encode_utf8(&mut [0; 4]))?,
    })
}

fn named(name: &str) -> Option<Key> {
    Key::ALL.iter().copied().find(|key| key.name() == name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    Writes,
    Edits,
    Nothing,
}

pub fn typing(key: keybinds::Key, held: Held) -> Typing {
    use keybinds::Key as Pressed;
    let has_command = held.ctrl != held.alt;
    match key {
        Pressed::Char(letter) if has_command && EDITS.contains(&letter.to_ascii_lowercase()) => Typing::Edits,
        Pressed::Char(_) | Pressed::Space if has_command => Typing::Nothing,
        Pressed::Char(_) | Pressed::Space => Typing::Writes,
        Pressed::Function(_) | Pressed::PageUp | Pressed::PageDown | Pressed::Insert => Typing::Nothing,
        Pressed::Ctrl | Pressed::Alt | Pressed::Shift => Typing::Nothing,
        _ => Typing::Edits,
    }
}

pub fn is_free(state: &State, typing: Typing) -> bool {
    typing == Typing::Nothing || !is_writing(state)
}

fn is_told(state: &State, key: keybinds::Key, held: Held) -> bool {
    let (typing, is_alone) = (typing(key, held), matches!(key, keybinds::Key::Ctrl | keybinds::Key::Alt | keybinds::Key::Shift));
    if is_writing(state) { typing == Typing::Nothing && !is_alone } else { typing != Typing::Writes || !state.shows_chat_input() }
}

fn held_with(key: Key, held: Held) -> Held {
    match key {
        Key::Ctrl => Held { ctrl: false, ..held },
        Key::Alt => Held { alt: false, ..held },
        Key::Shift => Held { shift: false, ..held },
        _ => held,
    }
}

#[derive(Default)]
pub struct Pointing {
    under: Option<Under>,
}

fn zoom_after(state: &State, steps: i32) -> i32 {
    (state.screen.room_level + steps.signum()).clamp(0, MAX_ROOM_LEVEL)
}

fn placed(state: &State, on_wall: bool, tile: Option<Tile>) -> Option<Heard> {
    let insert = state.placing.and_then(Placement::insert).filter(|insert| insert.wall == on_wall)?;
    let known = &state.boot.as_ref()?.gamedata.furnidata;
    let kind = if on_wall { known.wall(insert.type_id) } else { known.floor(insert.type_id) };
    let class = kind.map(|kind| class_of(kind, on_wall));
    let direction = Direction::of_degrees(state.furni.placing.as_ref().map_or(0, |ghost| ghost.direction));
    Some(PlaceFurni::new(class, tile, direction).into())
}

impl Pointing {
    pub fn heard(&mut self, state: &State, event: &Event, audience: &Audience) -> Vec<Heard> {
        let mut told = Vec::new();
        match *event {
            Event::Hover { x, y } if audience.hears(EventKind::Hover) => {
                let now = under(state, x, y);
                if self.under.replace(now) != Some(now) {
                    told.push(Hover { target: target_of(state, now) }.into());
                }
            }
            Event::Click { x, y } => {
                if audience.hears(EventKind::Click) {
                    told.push(Click::new(target_of(state, under(state, x, y)), tile_at(state, x, y), held(state.modifiers)).into());
                }
                if audience.hears(EventKind::PlaceFurni) && state.hover_wall.is_some() && !state.over_ui(x, y) {
                    told.extend(placed(state, true, None));
                }
            }
            Event::TileClicked { x, y } if audience.hears(EventKind::PlaceFurni) => {
                if floor_ghost(state).is_some_and(|ghost| (ghost.x, ghost.y) == (x, y)) {
                    told.extend(placed(state, false, Some(Tile { x, y })));
                }
            }
            Event::DoubleClick { x, y } if audience.hears(EventKind::DoubleClick) => {
                told.push(DoubleClick::new(target_of(state, under(state, x, y)), tile_at(state, x, y), held(state.modifiers)).into());
            }
            Event::RightClick { x, y } if audience.hears(EventKind::RightClick) => {
                told.push(RightClick::new(target_of(state, under(state, x, y)), tile_at(state, x, y), held(state.modifiers)).into());
            }
            Event::UseObject { target, .. } if audience.hears(EventKind::UseFurni) => {
                told.extend(furni_id(target).and_then(|id| furni_of(state, id)).map(|furni| UseFurni::new(furni).into()));
            }
            Event::KeyChord { key, mods, shift } if audience.hears(EventKind::KeyPressed) => {
                let held = Held { ctrl: mods.ctrl, alt: mods.alt, shift };
                if let Some(pressed) = key_of(key).filter(|_| is_told(state, key, held)) {
                    told.push(KeyPress::new(pressed, held_with(pressed, held)).into());
                }
            }
            Event::KeyLifted { key } if audience.hears(EventKind::KeyReleased) => {
                let lifted = key_of(key).filter(|_| is_told(state, key, held(state.modifiers)));
                told.extend(lifted.map(|key| KeyRelease { key }.into()));
            }
            Event::Zoom { level } if audience.hears(EventKind::Zoom) => told.extend(zoomed(state, level, false)),
            Event::Wheel { steps, x, y } if audience.hears(EventKind::Zoom) && state.modifiers.only_ctrl() && !state.over_ui(x, y) => {
                told.extend(zoomed(state, zoom_after(state, steps), true));
            }
            Event::MirrorRoom if audience.hears(EventKind::Mirror) => told.push(Mirror::new(!state.screen.mirrored).into()),
            Event::RoomEffect(effect) if audience.hears(EventKind::RoomShow) => {
                told.extend(show_of(effect).map(|show| RoomShowStart::new(show).into()));
            }
            _ => {}
        }
        told
    }
}

fn zoomed(state: &State, level: i32, by_wheel: bool) -> Option<Heard> {
    let now = state.screen.room_level;
    (level != now && state.cinematic.allows_zoom()).then(|| ZoomChange::new(zoom_of(now), zoom_of(level), by_wheel).into())
}

pub fn rewrite(event: &mut Event, before: &Heard, after: &Heard) {
    if let (Heard::Zoom(before), Heard::Zoom(after)) = (before, after)
        && before.to != after.to
    {
        *event = Event::Zoom { level: level_of(after.to) };
    }
}

// A plugin cannot stop the clicks on the windows: the user would not be able to switch it off.
pub fn can_stop(heard: &Heard) -> bool {
    let target = match heard {
        Heard::Click(click) => &click.target,
        Heard::DoubleClick(click) => &click.target,
        Heard::RightClick(click) => &click.target,
        _ => return true,
    };
    *target != Target::Window
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { ctrl: false, alt: false, shift: false };
    const CTRL: Held = Held { ctrl: true, ..NONE };

    #[test]
    fn every_key_of_the_plugins_is_one_of_the_client() {
        use keybinds::Key as Pressed;
        let functions = (1..=12).map(Pressed::Function);
        let written = ('a'..='z').chain('0'..='9').chain(['+', '-', ',', '.']).map(Pressed::Char);
        let named = [
            Pressed::Escape,
            Pressed::Enter,
            Pressed::Tab,
            Pressed::Erase,
            Pressed::Delete,
            Pressed::Insert,
            Pressed::Space,
            Pressed::Home,
            Pressed::End,
            Pressed::PageUp,
            Pressed::PageDown,
            Pressed::Up,
            Pressed::Down,
            Pressed::Left,
            Pressed::Right,
            Pressed::Ctrl,
            Pressed::Alt,
            Pressed::Shift,
        ];
        let found: std::collections::HashSet<Key> = functions.chain(written).chain(named).filter_map(key_of).collect();
        assert_eq!(Key::ALL.iter().filter(|key| !found.contains(key)).collect::<Vec<_>>(), Vec::<&Key>::new());
        assert_eq!((key_of(Pressed::Char('Q')), key_of(Pressed::Char('ñ'))), (Some(Key::Q), None));
    }

    #[test]
    fn a_letter_writes_and_a_command_does_not() {
        use keybinds::Key as Pressed;
        assert_eq!(typing(Pressed::Char('k'), NONE), Typing::Writes);
        assert_eq!(typing(Pressed::Char('k'), CTRL), Typing::Nothing);
        assert_eq!(typing(Pressed::Char('V'), CTRL), Typing::Edits);
        assert_eq!(typing(Pressed::Char('e'), Held { alt: true, ..CTRL }), Typing::Writes);
        assert_eq!((typing(Pressed::Function(6), NONE), typing(Pressed::Left, NONE)), (Typing::Nothing, Typing::Edits));
    }

    #[test]
    fn a_plugin_never_hears_what_is_written() {
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        let heard = |state: &State, key| {
            let event = Event::KeyChord { key, mods: Default::default(), shift: false };
            Pointing::default().heard(state, &event, &EventKind::ALL.iter().copied().collect()).len()
        };
        use keybinds::Key as Pressed;
        assert_eq!((heard(&engine.state, Pressed::Char('k')), heard(&engine.state, Pressed::Left)), (0, 1));
        engine.state.input = "h".into();
        let writing = [Pressed::Left, Pressed::Char('k'), Pressed::Erase, Pressed::Shift].map(|key| heard(&engine.state, key));
        assert_eq!((writing, heard(&engine.state, Pressed::Function(2))), ([0; 4], 1));
        assert!(is_free(&engine.state, Typing::Nothing) && !is_free(&engine.state, Typing::Writes));
    }

    #[test]
    fn the_clicks_on_windows_go_on() {
        assert!(!can_stop(&Click::new(Target::Window, None, NONE).into()));
        assert!(can_stop(&Click::new(Target::Wall, None, NONE).into()));
    }
}
