#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    pub fn none(self) -> bool {
        !self.ctrl && !self.shift && !self.alt
    }

    pub fn only_shift(self) -> bool {
        self.shift && !self.ctrl && !self.alt
    }

    pub fn only_ctrl(self) -> bool {
        self.ctrl && !self.shift && !self.alt
    }

    pub fn only_alt(self) -> bool {
        self.alt && !self.ctrl && !self.shift
    }
}
