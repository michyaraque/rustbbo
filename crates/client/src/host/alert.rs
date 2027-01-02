use crate::engine::pick::Target;

pub const FRANK: &str = "illumina_alert_illustrations_frank_neutral_png";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertKind {
    Alert,
    ModalAlert,
    Confirm,
    Simple { subtitle: String },
    Notice(Box<Notice>),
    ConfirmThen(ConfirmAction),
    ConfirmLabelled { action: ConfirmAction, ok: String, cancel: Option<String> },
    AlertThen(ConfirmAction),
    AlertLabelled { action: ConfirmAction, ok: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertLink {
    pub caption: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notice {
    pub subtitle: String,
    pub illustration: Option<&'static str>,
    pub link: Option<AlertLink>,
    pub on_close: Option<ConfirmAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    ReplenishRespect,
    AdoptDragon(i32),
    IgnoreUser(i32),
    WiredRollback,
    WiredReload,
    SpecialCommand(crate::modules::game_chat::commands::Special),
    WiredDeleteAllHolders,
    WiredLockAllChests,
    ChestLock,
    ChestUnlock,
    ChestWithdrawAll,
    BlockUser(i32),
    UnblockUser(i32),
    FindFriends,
    PurchaseNameChange,
    ReleaseNameReservation(i32),
    MarketplaceRecallAll,
    MarketplaceMarkAsSeen(i32),
    PrivateMarketplaceRecall(Option<i32>),
    MarketplaceOffer,
    PickUpRoomFurni(i32),
    CompostPlant(i32),
    AwaitBreeding { pet_id: i32, other_pet_id: i32 },
    GroupManageAlertClosed,
    RejectGroupInvitations,
    ForwardToRoom(i32),
    EnableRaidProtection,
    RemoveWallPhoto(i32),
    PickUpClubFurni(Target),
    RemoveObject(proto::messages::RemovedObject),
    VerifyEmail,
    UnlinkAccount,
    BuildersClubPlacement,
    ClaimIncomeReward(i8),
    StaffTool(crate::modules::game_moderation::staff_tool::StaffStep),
    DownloadTranslation(crate::modules::game_chat::translate::engine::Pair),
    ModerationNoticeClosed,
    JoinGuidedUser,
    PickResolution,
    ResetResolution(i32),
    FollowRoomLink,
    NeverAskPhone,
    RefuseWelcomeGifts,
    ClaimFeature(usize),
    MintCollectible,
    TransferCollectibles,
    OpenLootBox(i32),
    VisitPage,
    Reconnect,
    ShareTools(u32),
}
