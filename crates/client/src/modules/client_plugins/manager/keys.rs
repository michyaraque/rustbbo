use plugins::actions::{Action, Place};
use plugins::keys::{Key, Modifier, Shortcut};

use super::record::Record;
use crate::engine::keybinds::{self, Chord, Shortcuts};
use crate::modules::client_plugins::places;

/// A key of a plugin: the one its author chose, or the one the player put in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    pub action: usize,
    /// How the choice of the player is remembered.
    pub slot: String,
    pub shortcut: Shortcut,
    pub is_changed: bool,
}

pub fn text(shortcut: Shortcut) -> String {
    match shortcut.modifier {
        Some(modifier) => format!("{} {}", modifier.name(), shortcut.key.name()),
        None => shortcut.key.name().to_owned(),
    }
}

pub fn parse(text: &str) -> Option<Shortcut> {
    let (modifier, key) = match text.split_once(' ') {
        Some((held, key)) => (Some(*Modifier::ALL.iter().find(|modifier| modifier.name() == held)?), key),
        None => (None, text),
    };
    let key = *Key::ALL.iter().find(|known| known.name() == key)?;
    Some(Shortcut { modifier, key })
}

pub fn bound(actions: &[Action], record: Option<&Record>) -> Vec<Bound> {
    let mut found = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        let shortcuts = action.places.iter().filter_map(|place| if let Place::Key(shortcut) = place { Some(*shortcut) } else { None });
        for (nth, own) in shortcuts.enumerate() {
            let slot = if nth == 0 { action.path() } else { format!("{}/{nth}", action.path()) };
            let chosen = record.and_then(|record| record.keys.get(&slot)).and_then(|text| parse(text)).filter(|&chosen| chosen != own);
            found.push(Bound { action: index, slot, shortcut: chosen.unwrap_or(own), is_changed: chosen.is_some() });
        }
    }
    found
}

/// Whether the client already does something with a key.
pub fn is_of_the_client(shortcuts: &Shortcuts, shortcut: Shortcut) -> bool {
    let chords = keybinds::Shortcut::ALL.iter().filter_map(|&own| shortcuts.chord(own));
    chords.map(Chord::keys).any(|(key, mods)| places::shortcut(key, mods, false) == Some(shortcut))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action() -> Action {
        let places = vec![Place::Key(Shortcut::new(Key::F6)), Place::Key(Shortcut::with(Modifier::Shift, Key::F7))];
        Action { owner: "Night".into(), name: "still".into(), places: places.into(), ..Action::default() }
    }

    #[test]
    fn every_key_is_written_and_read_back() {
        for &key in Key::ALL {
            for modifier in Modifier::ALL.iter().copied().map(Some).chain([None]) {
                let shortcut = Shortcut { modifier, key };
                assert_eq!(parse(&text(shortcut)), Some(shortcut));
            }
        }
        assert_eq!((parse("Hyper F6"), parse("F60"), parse("")), (None, None, None));
    }

    #[test]
    fn the_player_changes_a_key_and_goes_back_to_the_first_one() {
        let mut record = Record::default();
        record.keys.insert("Night::still/1".into(), "Ctrl F9".into());
        let keys = bound(&[action()], Some(&record));
        let shown: Vec<_> = keys.iter().map(|key| (key.slot.as_str(), text(key.shortcut), key.is_changed)).collect();
        assert_eq!(shown, [("Night::still", "F6".to_owned(), false), ("Night::still/1", "Ctrl F9".to_owned(), true)]);
        assert!(bound(&[action()], None).iter().all(|key| !key.is_changed));
    }

    #[test]
    fn the_keys_of_the_client_are_known() {
        let shortcuts = Shortcuts::default();
        assert!(is_of_the_client(&shortcuts, Shortcut::new(Key::F11)));
        assert!(!is_of_the_client(&shortcuts, Shortcut::with(Modifier::Shift, Key::F11)));
        assert!(!is_of_the_client(&shortcuts, Shortcut::new(Key::F6)));
    }
}
