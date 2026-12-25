use plugins::keys::{Modifier, Shortcut};

use super::pointing::key_of;
use crate::engine::keybinds;

const PREFIX: char = ':';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    Key(Shortcut),
    Command(String),
}

pub fn shortcut(key: keybinds::Key, mods: keybinds::Mods, shift: bool) -> Option<Shortcut> {
    let key = key_of(key)?;
    let held = [(mods.ctrl || mods.command, Modifier::Ctrl), (mods.alt, Modifier::Alt), (shift, Modifier::Shift)];
    let mut held = held.into_iter().filter(|(is_held, _)| *is_held).map(|(_, modifier)| modifier);
    let modifier = held.next();
    held.next().is_none().then_some(Shortcut { modifier, key })
}

pub fn command(line: &str) -> Option<(String, String)> {
    let line = line.trim().strip_prefix(PREFIX)?;
    let (command, words) = line.split_once(' ').unwrap_or((line, ""));
    (!command.is_empty()).then(|| (command.to_lowercase(), words.to_owned()))
}

#[cfg(test)]
mod tests {
    use plugins::keys::Key;

    use super::*;

    #[test]
    fn a_command_is_a_word_behind_a_colon() {
        assert_eq!(command(" :Clone Pip now"), Some(("clone".into(), "Pip now".into())));
        assert_eq!(command(":clone"), Some(("clone".into(), String::new())));
        assert_eq!((command("clone Pip"), command(": x hola"), command(":")), (None, None, None));
    }

    #[test]
    fn a_shortcut_takes_one_modifier_at_most() {
        let mods = keybinds::Mods { ctrl: true, ..Default::default() };
        assert_eq!(shortcut(keybinds::Key::Function(6), Default::default(), false), Some(Shortcut::new(Key::F6)));
        assert_eq!(shortcut(keybinds::Key::Function(12), mods, false), Some(Shortcut::with(Modifier::Ctrl, Key::F12)));
        assert_eq!(shortcut(keybinds::Key::Function(1), mods, true), None);
        assert_eq!(shortcut(keybinds::Key::Char('b'), mods, false), Some(Shortcut::with(Modifier::Ctrl, Key::B)));
        let command = keybinds::Mods { command: true, ..Default::default() };
        assert_eq!(shortcut(keybinds::Key::Char('b'), command, false), Some(Shortcut::with(Modifier::Ctrl, Key::B)));
        assert_eq!(shortcut(keybinds::Key::Char('?'), Default::default(), false), None);
    }
}
