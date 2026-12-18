#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Tab,
    F11,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub shortcut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Cancel,
    Submit,
    FocusNext,
    ToggleFullscreen,
    ZoomIn,
    ZoomOut,
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    Nothing,
    Ctrl,
    Shortcut,
}

impl Needs {
    fn met(self, mods: Mods) -> bool {
        match self {
            Needs::Nothing => true,
            Needs::Ctrl => mods.ctrl,
            Needs::Shortcut => mods.shortcut,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Binding {
    key: Key,
    needs: Needs,
    action: Action,
}

const DEFAULTS: [Binding; 9] = [
    Binding { key: Key::Escape, needs: Needs::Nothing, action: Action::Cancel },
    Binding { key: Key::Enter, needs: Needs::Nothing, action: Action::Submit },
    Binding { key: Key::Tab, needs: Needs::Nothing, action: Action::FocusNext },
    Binding { key: Key::F11, needs: Needs::Nothing, action: Action::ToggleFullscreen },
    Binding { key: Key::Char('+'), needs: Needs::Ctrl, action: Action::ZoomIn },
    Binding { key: Key::Char('='), needs: Needs::Ctrl, action: Action::ZoomIn },
    Binding { key: Key::Char('-'), needs: Needs::Ctrl, action: Action::ZoomOut },
    Binding { key: Key::Char('v'), needs: Needs::Shortcut, action: Action::Paste },
    Binding { key: Key::Char('V'), needs: Needs::Shortcut, action: Action::Paste },
];

#[derive(Debug, Clone)]
pub struct Keybinds {
    bindings: Vec<Binding>,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self { bindings: DEFAULTS.to_vec() }
    }
}

impl Keybinds {
    pub fn action(&self, key: Key, mods: Mods) -> Option<Action> {
        self.bindings.iter().find(|b| b.key == key && b.needs.met(mods)).map(|b| b.action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, shortcut: false };
    const CTRL: Mods = Mods { ctrl: true, shortcut: true };

    #[test]
    fn named_keys_map_to_their_actions() {
        let keys = Keybinds::default();
        assert_eq!(keys.action(Key::Escape, NONE), Some(Action::Cancel));
        assert_eq!(keys.action(Key::Enter, NONE), Some(Action::Submit));
        assert_eq!(keys.action(Key::Tab, NONE), Some(Action::FocusNext));
        assert_eq!(keys.action(Key::F11, NONE), Some(Action::ToggleFullscreen));
    }

    #[test]
    fn shortcuts_need_their_modifier() {
        let keys = Keybinds::default();
        assert_eq!(keys.action(Key::Char('+'), CTRL), Some(Action::ZoomIn));
        assert_eq!(keys.action(Key::Char('+'), NONE), None);
        assert_eq!(keys.action(Key::Char('V'), CTRL), Some(Action::Paste));
        assert_eq!(keys.action(Key::Char('v'), NONE), None);
        assert_eq!(keys.action(Key::Char('a'), CTRL), None);
    }
}
