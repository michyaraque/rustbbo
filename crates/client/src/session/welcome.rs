use crate::host::ToolbarIcon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Icon(ToolbarIcon),
    RoomGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Navigator,
    OwnRooms,
    Quests,
    Games,
}

impl Target {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Navigator => "NAVIGATOR",
            Self::OwnRooms => "NAVIGATOR_ME_TAB",
            Self::Quests => "QUESTS",
            Self::Games => "GAMES",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WelcomePrompt {
    pub anchor: Anchor,
    pub text: &'static str,
    pub side: Side,
    pub target: Option<Target>,
}
