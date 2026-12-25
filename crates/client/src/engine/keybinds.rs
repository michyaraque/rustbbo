use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Tab,
    Erase,
    Delete,
    Insert,
    Space,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Ctrl,
    Alt,
    Shift,
    Function(u8),
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    First,
    Repeated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub command: bool,
    pub shortcut: bool,
}

impl Mods {
    pub fn type_nothing(self) -> bool {
        self.command || (self.ctrl && !self.alt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Fullscreen,
    ZoomIn,
    ZoomOut,
    Navigator,
    Inventory,
    Catalog,
    Performance,
}

impl Shortcut {
    pub const ALL: [Shortcut; 7] =
        [Self::Fullscreen, Self::ZoomIn, Self::ZoomOut, Self::Navigator, Self::Inventory, Self::Catalog, Self::Performance];

    pub fn tag(self) -> &'static str {
        match self {
            Self::Fullscreen => "fullscreen",
            Self::ZoomIn => "zoom_in",
            Self::ZoomOut => "zoom_out",
            Self::Navigator => "navigator",
            Self::Inventory => "inventory",
            Self::Catalog => "catalog",
            Self::Performance => "performance",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Cancel,
    Submit,
    FocusNext,
    Paste,
    Shortcut(Shortcut),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modifier {
    None,
    Ctrl,
    Alt,
    Command,
    CtrlCommand,
}

impl Modifier {
    const ALL: [Self; 5] = [Self::None, Self::Ctrl, Self::Alt, Self::Command, Self::CtrlCommand];

    fn held(mods: Mods) -> Option<Self> {
        Self::ALL.into_iter().find(|modifier| {
            let held = modifier.mods();
            (held.ctrl, held.alt, held.command) == (mods.ctrl, mods.alt, mods.command)
        })
    }

    fn mods(self) -> Mods {
        let nothing = Mods::default();
        match self {
            Self::None => nothing,
            Self::Ctrl => Mods { ctrl: true, ..nothing },
            Self::Alt => Mods { alt: true, ..nothing },
            Self::Command => Mods { command: true, ..nothing },
            Self::CtrlCommand => Mods { ctrl: true, command: true, ..nothing },
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Command => "Cmd",
            Self::CtrlCommand => "Ctrl Cmd",
        }
    }
}

const LAST_FUNCTION_KEY: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    key: Key,
    modifier: Modifier,
}

impl Chord {
    pub fn pressed(key: Key, mods: Mods) -> Option<Self> {
        let modifier = Modifier::held(mods)?;
        let key = match key {
            Key::Function(n) if (1..=LAST_FUNCTION_KEY).contains(&n) => key,
            Key::Char(c) if modifier != Modifier::None && !c.is_whitespace() && !c.is_control() => {
                Key::Char(c.to_lowercase().next().unwrap_or(c))
            }
            _ => return None,
        };
        Some(Self { key, modifier })
    }

    pub fn keys(self) -> (Key, Mods) {
        (self.key, self.modifier.mods())
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (held, key) = text.rsplit_once(' ').unwrap_or(("", text));
        let modifier = Modifier::ALL.into_iter().find(|modifier| modifier.name() == held)?;
        let mut chars = key.chars();
        let key = match (chars.next()?, chars.as_str()) {
            (c, "") => Key::Char(c),
            ('F', number) => Key::Function(number.parse().ok()?),
            _ => return None,
        };
        Self::pressed(key, modifier.mods())
    }

    fn is_paste(self) -> bool {
        self.key == Key::Char('v') && matches!(self.modifier, Modifier::Ctrl | Modifier::Command)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifier != Modifier::None {
            write!(f, "{} ", self.modifier.name())?;
        }
        match self.key {
            Key::Function(n) => write!(f, "F{n}"),
            Key::Char(c) => write!(f, "{}", c.to_uppercase()),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcuts {
    chords: [Option<Chord>; Shortcut::ALL.len()],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keyboard {
    Usual,
    Mac,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self::of_a(if cfg!(target_os = "macos") { Keyboard::Mac } else { Keyboard::Usual })
    }
}

impl Shortcuts {
    fn of_a(keyboard: Keyboard) -> Self {
        let (fullscreen, zoom) = match keyboard {
            Keyboard::Usual => (Chord { key: Key::Function(11), modifier: Modifier::None }, Modifier::Ctrl),
            Keyboard::Mac => (Chord { key: Key::Char('f'), modifier: Modifier::CtrlCommand }, Modifier::Command),
        };
        let mut shortcuts = Self { chords: [None; Shortcut::ALL.len()] };
        shortcuts.set(Shortcut::Fullscreen, Some(fullscreen));
        shortcuts.set(Shortcut::ZoomIn, Some(Chord { key: Key::Char('+'), modifier: zoom }));
        shortcuts.set(Shortcut::ZoomOut, Some(Chord { key: Key::Char('-'), modifier: zoom }));
        shortcuts
    }

    pub fn chord(&self, shortcut: Shortcut) -> Option<Chord> {
        self.chords[shortcut as usize]
    }

    pub fn set(&mut self, shortcut: Shortcut, chord: Option<Chord>) {
        if chord.is_some() {
            for other in self.chords.iter_mut().filter(|other| **other == chord) {
                *other = None;
            }
        }
        self.chords[shortcut as usize] = chord;
    }

    fn of(&self, chord: Chord) -> Option<Shortcut> {
        Shortcut::ALL.into_iter().find(|&shortcut| self.chord(shortcut) == Some(chord))
    }

    pub fn action(&self, key: Key, mods: Mods) -> Option<Action> {
        match key {
            Key::Escape => return Some(Action::Cancel),
            Key::Enter => return Some(Action::Submit),
            Key::Tab => return Some(Action::FocusNext),
            Key::Char('v' | 'V') if mods.shortcut => return Some(Action::Paste),
            _ => {}
        }
        let chord = Chord::pressed(key, mods)?;
        let unshifted_plus = (chord.key == Key::Char('=')).then_some(Chord { key: Key::Char('+'), ..chord });
        self.of(chord).or_else(|| self.of(unshifted_plus?)).map(Action::Shortcut)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Cancelled,
    Cleared,
    Bound(Chord),
    Refused,
}

impl Binding {
    pub fn of(key: Key, mods: Mods) -> Self {
        match key {
            Key::Escape => Self::Cancelled,
            Key::Erase | Key::Delete => Self::Cleared,
            _ => Chord::pressed(key, mods).filter(|chord| !chord.is_paste()).map_or(Self::Refused, Self::Bound),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, alt: false, command: false, shortcut: false };
    const CTRL: Mods = Mods { ctrl: true, shortcut: true, ..NONE };
    const ALT: Mods = Mods { alt: true, ..NONE };
    const ALT_GR: Mods = Mods { ctrl: true, alt: true, ..NONE };
    const COMMAND: Mods = Mods { command: true, shortcut: true, ..NONE };
    const CTRL_COMMAND: Mods = Mods { ctrl: true, ..COMMAND };

    #[test]
    fn named_keys_map_to_their_actions() {
        let keys = Shortcuts::default();
        assert_eq!(keys.action(Key::Escape, NONE), Some(Action::Cancel));
        assert_eq!(keys.action(Key::Enter, NONE), Some(Action::Submit));
        assert_eq!(keys.action(Key::Tab, NONE), Some(Action::FocusNext));
        assert_eq!(keys.action(Key::Function(11), NONE), Some(Action::Shortcut(Shortcut::Fullscreen)));
        assert_eq!(keys.action(Key::Function(10), NONE), None);
    }

    #[test]
    fn letters_need_exactly_one_modifier() {
        let mut keys = Shortcuts::default();
        assert_eq!(keys.action(Key::Char('+'), CTRL), Some(Action::Shortcut(Shortcut::ZoomIn)));
        assert_eq!(keys.action(Key::Char('='), CTRL), Some(Action::Shortcut(Shortcut::ZoomIn)));
        assert_eq!(keys.action(Key::Char('+'), NONE), None);
        assert_eq!(keys.action(Key::Char('+'), ALT_GR), None);
        assert_eq!(keys.action(Key::Char('V'), CTRL), Some(Action::Paste));
        assert_eq!(keys.action(Key::Char('v'), NONE), None);
        keys.set(Shortcut::Catalog, Chord::pressed(Key::Char('K'), ALT));
        assert_eq!(keys.action(Key::Char('k'), ALT), Some(Action::Shortcut(Shortcut::Catalog)));
        assert_eq!(keys.action(Key::Char('k'), CTRL), None);
    }

    #[test]
    fn a_chord_belongs_to_one_shortcut() {
        let mut keys = Shortcuts::default();
        let f11 = keys.chord(Shortcut::Fullscreen);
        keys.set(Shortcut::Navigator, f11);
        assert_eq!((keys.chord(Shortcut::Fullscreen), keys.chord(Shortcut::Navigator)), (None, f11));
        keys.set(Shortcut::Navigator, None);
        assert_eq!(keys.chord(Shortcut::Navigator), None);
    }

    #[test]
    fn chords_survive_their_text() {
        for (key, mods, text) in [
            (Key::Function(5), NONE, "F5"),
            (Key::Char('k'), CTRL, "Ctrl K"),
            (Key::Char('+'), ALT, "Alt +"),
            (Key::Char('k'), COMMAND, "Cmd K"),
            (Key::Char('f'), CTRL_COMMAND, "Ctrl Cmd F"),
        ] {
            let chord = Chord::pressed(key, mods).unwrap();
            assert_eq!(chord.to_string(), text);
            assert_eq!(Chord::parse(text), Some(chord));
        }
        for text in ["", "K", "F13", "Shift K", "Ctrl ", "Cmd Ctrl K"] {
            assert_eq!(Chord::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_mac_uses_its_command_key() {
        let mut keys = Shortcuts::of_a(Keyboard::Mac);
        assert_eq!(keys.action(Key::Char('f'), CTRL_COMMAND), Some(Action::Shortcut(Shortcut::Fullscreen)));
        assert_eq!(keys.action(Key::Char('='), COMMAND), Some(Action::Shortcut(Shortcut::ZoomIn)));
        assert_eq!((keys.action(Key::Char('v'), COMMAND), keys.action(Key::Char('-'), CTRL)), (Some(Action::Paste), None));
        let Binding::Bound(chord) = Binding::of(Key::Char('K'), COMMAND) else { panic!("the key was refused") };
        keys.set(Shortcut::Catalog, Some(chord));
        assert_eq!(keys.action(Key::Char('k'), COMMAND), Some(Action::Shortcut(Shortcut::Catalog)));
        assert_eq!(Binding::of(Key::Char('v'), COMMAND), Binding::Refused);
    }

    #[test]
    fn keys_held_with_a_modifier_type_nothing_except_with_alt() {
        assert_eq!([NONE, ALT, ALT_GR].map(Mods::type_nothing), [false; 3]);
        assert_eq!([CTRL, COMMAND, CTRL_COMMAND].map(Mods::type_nothing), [true; 3]);
    }

    #[test]
    fn keys_that_type_or_paste_cannot_be_bound() {
        assert_eq!(Binding::of(Key::Escape, NONE), Binding::Cancelled);
        assert_eq!(Binding::of(Key::Erase, NONE), Binding::Cleared);
        assert_eq!(Binding::of(Key::Char('a'), NONE), Binding::Refused);
        assert_eq!(Binding::of(Key::Char('v'), CTRL), Binding::Refused);
        assert!(matches!(Binding::of(Key::Char('a'), CTRL), Binding::Bound(_)));
    }
}
