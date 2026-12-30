#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Vsync,
    Performance,
    AvatarVolume,
    MuteInBackground,
    Translator,
    Incoming,
    Outgoing,
    CameraFollow,
    ClickThrough,
    WiredWarning,
    Invites,
    KeepPrevious,
}

impl Switch {
    pub const ALL: [Self; 12] = [
        Self::Vsync,
        Self::Performance,
        Self::AvatarVolume,
        Self::MuteInBackground,
        Self::Translator,
        Self::Incoming,
        Self::Outgoing,
        Self::CameraFollow,
        Self::ClickThrough,
        Self::WiredWarning,
        Self::Invites,
        Self::KeepPrevious,
    ];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lent([Option<bool>; Switch::ALL.len()]);

impl Lent {
    pub fn of(&self, switch: Switch) -> Option<bool> {
        self.0[switch as usize]
    }

    pub fn lend(&mut self, switch: Switch, is_on: bool) {
        self.0[switch as usize] = Some(is_on);
    }

    pub fn end(&mut self, switch: Switch) {
        self.0[switch as usize] = None;
    }
}
