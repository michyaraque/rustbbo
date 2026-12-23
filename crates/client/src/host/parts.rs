use super::State;

/// A part of the screen that can be hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudPart {
    Info,
    RoomTools,
    Side,
    Friends,
    Bar,
    IgnoredMark,
}

impl HudPart {
    fn of_module(name: &str) -> Option<Self> {
        Some(match name {
            "game_infostand" => Self::Info,
            "game_room_tools" => Self::RoomTools,
            "game_friend_bar" => Self::Friends,
            "game_purse" => Self::Side,
            "client_toolbar" => Self::Bar,
            _ => return None,
        })
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The parts of the screen that are not shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HiddenParts(u8);

impl HiddenParts {
    pub fn hide(&mut self, part: HudPart) {
        self.0 |= part.bit();
    }

    pub fn show(&mut self, part: HudPart) {
        self.0 &= !part.bit();
    }

    pub fn with(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }

    pub fn contains(self, part: HudPart) -> bool {
        self.0 & part.bit() != 0
    }

    /// Whether a module draws a part that is hidden.
    pub fn covers(self, module: &str) -> bool {
        self.0 != 0 && HudPart::of_module(module).is_some_and(|part| self.contains(part))
    }
}

impl State {
    pub fn hide_parts(&mut self, hidden: HiddenParts) {
        self.hidden_parts = hidden;
        self.extensions.set_hidden(hidden.contains(HudPart::Side));
        if hidden.contains(HudPart::Info) {
            self.hud.infostand = None;
            self.extensions.set_floor(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_hidden_until_it_is_shown_again() {
        let mut hidden = HiddenParts::default();
        assert!(!hidden.covers("game_infostand"));
        hidden.hide(HudPart::Info);
        hidden.hide(HudPart::Bar);
        assert!(hidden.covers("game_infostand") && hidden.covers("client_toolbar") && !hidden.covers("game_room"));
        hidden.show(HudPart::Info);
        assert!(!hidden.covers("game_infostand") && hidden.with(HiddenParts::default()).contains(HudPart::Bar));
    }
}
