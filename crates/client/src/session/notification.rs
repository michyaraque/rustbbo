use proto::messages::{CollectibleItem, GuideTicket, PetFigure};

use crate::session::welcome::WelcomePrompt;

pub const LIGHT_SETTINGS_LINK: &str = "settings/graphics/lighting";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationStyle {
    Info,
    Achievement,
    BadgeReceived,
    Respect,
    RecyclerFinished,
    PetLevel,
    RoomMessagesPosted,
    SoundMachine,
    Wired,
    HabbiconReceived,
    Earning,
    FriendOnline,
    TreasureHunt,
    NftOpening,
    Limited,
}

impl NotificationStyle {
    pub fn key(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Achievement => "achievement",
            Self::BadgeReceived => "badge_received",
            Self::Respect => "respect",
            Self::RecyclerFinished => "recyclerok",
            Self::PetLevel => "petlevel",
            Self::RoomMessagesPosted => "roommessagesposted",
            Self::SoundMachine => "soundmachine",
            Self::Wired => "wired",
            Self::HabbiconReceived => "habbicon_received",
            Self::Earning => "earning",
            Self::FriendOnline => "friendonline",
            Self::TreasureHunt => "treasure_hunt",
            Self::NftOpening => "nft_opening",
            Self::Limited => "ltd",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum NotificationIcon {
    #[default]
    Style,
    Asset(String),
    Badge(String),
    Url(String),
    Pet(PetFigure),
    Face(String),
    Head(String),
    Collectible(Box<CollectibleItem>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationId {
    WiredClickSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub text: String,
    pub style: NotificationStyle,
    pub icon: NotificationIcon,
    pub link: Option<String>,
    pub display_ms: Option<u32>,
    pub id: Option<NotificationId>,
    pub stays: bool,
    pub toggles: bool,
}

impl Notification {
    pub fn new(text: impl Into<String>, style: NotificationStyle) -> Self {
        Self {
            text: text.into(),
            style,
            icon: NotificationIcon::Style,
            link: None,
            display_ms: None,
            id: None,
            stays: false,
            toggles: false,
        }
    }

    pub fn icon(mut self, icon: NotificationIcon) -> Self {
        self.icon = icon;
        self
    }

    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    pub fn display_ms(mut self, ms: u32) -> Self {
        self.display_ms = Some(ms);
        self
    }

    pub fn id(mut self, id: NotificationId) -> Self {
        self.id = Some(id);
        self
    }

    pub fn stays(mut self) -> Self {
        self.stays = true;
        self
    }

    pub fn toggles(mut self) -> Self {
        self.toggles = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpRequest {
    Toggle,
    ReportUser { user_id: i32 },
    ReportInstantMessages { user_id: i32 },
    ReportRoom { room_id: i32, name: String },
    ReportPhoto { user_id: i32, user_name: String, extra_data_id: String, room_object_id: i32 },
    ReportForumThread { group_id: i32, thread_id: i32 },
    ReportForumMessage { group_id: i32, thread_id: i32, message_id: i32 },
    ReportGuideSession,
    Feedback(&'static str),
    GuideTool,
    Guide(GuideTicket),
    Way,
    SafetyBooklet,
    Sanctions,
    ReportStatus,
    Welcome(WelcomePrompt),
}
