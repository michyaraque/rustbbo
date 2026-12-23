#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarIcon {
    Home,
    Navigator,
    Progression,
    Games,
    Stories,
    Catalogue,
    Builder,
    Inventory,
    MeMenu,
    WiredMenu,
    Camera,
}

impl ToolbarIcon {
    pub const ALL: [ToolbarIcon; 11] = [
        Self::Home,
        Self::Navigator,
        Self::Progression,
        Self::Games,
        Self::Stories,
        Self::Catalogue,
        Self::Builder,
        Self::Inventory,
        Self::MeMenu,
        Self::WiredMenu,
        Self::Camera,
    ];

    pub fn region(self) -> &'static str {
        match self {
            Self::Home => "HOME",
            Self::Navigator => "NAVIGATOR",
            Self::Progression => "PROGRESSION",
            Self::Games => "GAMES",
            Self::Stories => "STORIES",
            Self::Catalogue => "CATALOGUE",
            Self::Builder => "BUILDER",
            Self::Inventory => "INVENTORY",
            Self::MeMenu => "MEMENU",
            Self::WiredMenu => "WIRED_MENU",
            Self::Camera => "CAMERA",
        }
    }

    pub fn from_region(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.region() == name)
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&i| i == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressionItem {
    DailyTasks,
    Quests,
    Achievements,
    Leaderboards,
    Introduction,
}

impl ProgressionItem {
    pub const ALL: [ProgressionItem; 5] = [Self::DailyTasks, Self::Quests, Self::Achievements, Self::Leaderboards, Self::Introduction];

    pub fn name(self) -> &'static str {
        match self {
            Self::DailyTasks => "dailytasks",
            Self::Quests => "quests",
            Self::Achievements => "achievements",
            Self::Leaderboards => "leaderboards",
            Self::Introduction => "introduction",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HudLayout {
    pub toolbar_right: i32,
    pub toolbar_area: i32,
    pub friend_bar: i32,
    pub room_tools_right: i32,
    pub icons: [Option<ui::skin::Rect>; ToolbarIcon::ALL.len()],
    pub credits: Option<ui::skin::Rect>,
    pub bounce: Option<(ToolbarIcon, i32)>,
    pub chat_extra: Option<ui::skin::Rect>,
    pub chat_beside: i32,
    pub chat_top: Option<i32>,
    pub chat_reminder: Option<ui::skin::Rect>,
    pub infostand: Option<ui::skin::Rect>,
}
