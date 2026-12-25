use ui::edit::Key as EditKey;
use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

use crate::engine::keybinds;

pub fn key_code(key: &Key) -> Option<i32> {
    match key {
        Key::Named(NamedKey::Enter) => Some(13),
        Key::Named(NamedKey::Space) => Some(32),
        Key::Named(NamedKey::ArrowLeft) => Some(37),
        Key::Named(NamedKey::ArrowUp) => Some(38),
        Key::Named(NamedKey::ArrowRight) => Some(39),
        Key::Named(NamedKey::ArrowDown) => Some(40),
        Key::Character(c) => {
            let mut chars = c.chars();
            let ch = chars.next().filter(|_| chars.next().is_none())?.to_ascii_uppercase();
            (ch.is_ascii_uppercase() || ch.is_ascii_digit()).then_some(ch as i32)
        }
        _ => None,
    }
}

fn function_key(key: NamedKey) -> Option<u8> {
    const KEYS: [NamedKey; 12] = [
        NamedKey::F1,
        NamedKey::F2,
        NamedKey::F3,
        NamedKey::F4,
        NamedKey::F5,
        NamedKey::F6,
        NamedKey::F7,
        NamedKey::F8,
        NamedKey::F9,
        NamedKey::F10,
        NamedKey::F11,
        NamedKey::F12,
    ];
    KEYS.iter().zip(1..).find(|(named, _)| **named == key).map(|(_, number)| number)
}

fn bound_key(key: &Key) -> Option<keybinds::Key> {
    match key {
        Key::Named(NamedKey::Escape) => Some(keybinds::Key::Escape),
        Key::Named(NamedKey::Enter) => Some(keybinds::Key::Enter),
        Key::Named(NamedKey::Tab) => Some(keybinds::Key::Tab),
        Key::Named(NamedKey::Backspace) => Some(keybinds::Key::Erase),
        Key::Named(NamedKey::Delete) => Some(keybinds::Key::Delete),
        Key::Named(NamedKey::Insert) => Some(keybinds::Key::Insert),
        Key::Named(NamedKey::Space) => Some(keybinds::Key::Space),
        Key::Named(NamedKey::Home) => Some(keybinds::Key::Home),
        Key::Named(NamedKey::End) => Some(keybinds::Key::End),
        Key::Named(NamedKey::PageUp) => Some(keybinds::Key::PageUp),
        Key::Named(NamedKey::PageDown) => Some(keybinds::Key::PageDown),
        Key::Named(NamedKey::ArrowUp) => Some(keybinds::Key::Up),
        Key::Named(NamedKey::ArrowDown) => Some(keybinds::Key::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(keybinds::Key::Left),
        Key::Named(NamedKey::ArrowRight) => Some(keybinds::Key::Right),
        Key::Named(NamedKey::Control) => Some(keybinds::Key::Ctrl),
        Key::Named(NamedKey::Alt) => Some(keybinds::Key::Alt),
        Key::Named(NamedKey::Shift) => Some(keybinds::Key::Shift),
        Key::Named(named) => function_key(*named).map(keybinds::Key::Function),
        Key::Character(c) => {
            let mut chars = c.chars();
            chars.next().filter(|_| chars.next().is_none()).map(keybinds::Key::Char)
        }
        _ => None,
    }
}

#[cfg(target_os = "macos")]
pub fn chord_key(event: &KeyEvent, alt: bool) -> Option<keybinds::Key> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    bound_key(&if alt { event.key_without_modifiers() } else { event.logical_key.clone() })
}

#[cfg(not(target_os = "macos"))]
pub fn chord_key(event: &KeyEvent, _alt: bool) -> Option<keybinds::Key> {
    bound_key(&event.logical_key)
}

pub fn edit_key(key: &Key, shortcut: bool) -> Option<EditKey> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(EditKey::Left),
        Key::Named(NamedKey::ArrowRight) => Some(EditKey::Right),
        Key::Named(NamedKey::ArrowUp) => Some(EditKey::Up),
        Key::Named(NamedKey::ArrowDown) => Some(EditKey::Down),
        Key::Named(NamedKey::Home) => Some(EditKey::Home),
        Key::Named(NamedKey::End) => Some(EditKey::End),
        Key::Named(NamedKey::Backspace) => Some(EditKey::Backspace),
        Key::Named(NamedKey::Delete) => Some(EditKey::Delete),
        Key::Character(c) if shortcut => match c.to_ascii_lowercase().as_str() {
            "a" => Some(EditKey::SelectAll),
            "c" => Some(EditKey::Copy),
            "x" => Some(EditKey::Cut),
            _ => None,
        },
        _ => None,
    }
}
