use crate::engine::pick::Target;
use crate::modules::game_furni::widget::{FurniWidget, OwnedItem};
use crate::modules::game_sound::{MusicEvent, SoundRequest};
use crate::session::notification::{HelpRequest, Notification, NotificationId};

use super::{Alert, ConfirmAction, Focus, ProgressionItem, ToolbarIcon};

#[derive(Debug, Clone)]
pub enum Event {
    Connected,
    Authenticated { account_id: i32 },
    Disconnected { reason: String },
    ServerDisconnect { reason: i32 },
    LocalServer { url: String },
    TicketRequired,
    TicketEntered { environment: String, ticket: String },
    ExitRequested,
    WiredVariablesReady,
    WiredSetup(crate::wired::setup::SetupOrder),
    HighScoreDisplay { id: i32, show: bool },
    HotelViewReady,
    OnboardingFinished,
    Press { x: f32, y: f32 },
    Click { x: f32, y: f32 },
    RightClick { x: f32, y: f32 },
    MiddlePress { x: f32, y: f32 },
    MiddleRelease,
    DoubleClick { x: f32, y: f32 },
    Release { x: f32, y: f32 },
    Hover { x: f32, y: f32 },
    PointerLeft,
    Wheel { steps: i32, x: f32, y: f32 },
    KeyDown { code: i32 },
    KeyUp { code: i32 },
    KeyLifted { key: crate::engine::keybinds::Key },
    KeyChord { key: crate::engine::keybinds::Key, mods: crate::engine::keybinds::Mods, shift: bool },
    Zoom { level: i32 },
    MirrorRoom,
    MoveCamera(crate::scene::camera_move::CameraMove),
    RoomEffect(proto::messages::SpecialRoomEffect),
    TakeScreenshot(crate::scene::screenshot::Options),
    LocalChat(proto::messages::Chat),
    Drag { dx: f32, dy: f32 },
    Text { line: String, shift: bool },
    FileDropped(std::path::PathBuf),
    Rehearse(String),
    NotRehearsed(crate::modules::client_demo::rehearsal::Refusal),
    Submit { focus: Focus },
    FocusNext { owner: &'static str, field: &'static str, backward: bool },
    Cancel { focus: Focus },
    Toolbar(ToolbarIcon),
    ToggleCamera(CameraOrigin),
    LikeRoom,
    AnswerQuiz(proto::messages::Vote),
    PhotoTaken { photos: usize, is_full: bool },
    OpenWallPhoto { id: i32 },
    OpenInventoryPhoto { type_id: i32, data: String },
    Progression(ProgressionItem),
    OpenCatalogPage(String),
    ConfirmPurchase { page_id: i32, offer_id: i32 },
    OpenCatalogPageById { page_id: i32, offer_id: i32 },
    ExtendRoomAd(Box<RoomAdExtension>),
    OpenNavigator { at: Option<(i32, i32)> },
    NavigatorSearch { code: &'static str },
    NavigatorSearchFilter { code: &'static str, filter: String },
    RoomSessionStarted { room_id: i32 },
    RoomEntered { room_id: i32 },
    DoorbellRequested { room_id: i32, room_name: String },
    RoomPasswordRequested { room_id: i32, room_name: String },
    NavigatorAlert { title: String, text: String },
    EditRoomFilter { room_id: i32 },
    RaidProtectionAvailable(bool),
    RoomLeft,
    ToggleChatHistory,
    ToggleSettings,
    Update(crate::modules::client_update::UpdateRequest),
    ToggleRoomInfo,
    TileClicked { x: i32, y: i32 },
    Touch(crate::modules::game_room::click::Touched),
    UseObject { target: Target, from: crate::modules::game_furni::actions::UseFrom },
    Selected(Option<Target>),
    StickieDataReceived { id: i32 },
    SpamWallPostItRequested { item_id: i32, location: String, object_type: String },
    Alert(Alert),
    Confirmed(ConfirmAction),
    Dismissed(ConfirmAction),
    ConfirmWithdrawn(ConfirmAction),
    FlyToIcon(Box<Flight>),
    ShowAchievements { category: Option<String> },
    Quests(crate::modules::game_quests::QuestsEvent),
    SnowWar(crate::modules::game_snowwar::SnowWarEvent),
    RoomCompetitionAllowed,
    LeaveToHotelView,
    Sound(SoundRequest),
    Music(MusicEvent),
    FriendList(FriendListAction),
    AskForFriend { id: i32, name: String },
    FriendRequestAnswered { id: i32 },
    GroupBadgeImage { code: String },
    Messenger(MessengerAction),
    PrivateMessage { chat: i32, text: String },
    FriendOnline { id: i32, online: bool },
    Conversations { open: usize, unread: bool },
    Notify(Notification),
    NotificationDialog(proto::messages::NotificationDialog),
    NotificationToggled { id: NotificationId, stopped: bool },
    DismissNotification(NotificationId),
    Help(HelpRequest),
    WiredUserClickHandled(proto::messages::WiredClickUserResponse),
    WiredAchievementsUpdated,
    WiredSafetyWarning,
    WiredWarningOptOut(OptOut),
    FurnitureLabelSettings { furni_id: i32 },
    AreaHideRequested { furni_id: i32 },
    CollectiblesReloaded,
    Dimmer(crate::scene::room_tint::DimmerEvent),
    OpenCatalogOffer { offer_id: i32 },
    OpenWarehouseFurni { type_id: i32, wall: bool },
    Recycler(crate::session::recycler::RecyclerEvent),
    BuyCollectible(Box<crate::collectibles::purchase::CollectiblePurchase>),
    ClubChanged,
    ShowClubBenefits,
    EarningsIndicator(bool),
    ClientLink(String),
    StopAssistant(String),
    Moderation(crate::modules::game_moderation::ModerationEvent),
    BadgeGranted(proto::messages::Badge),
    ClientLinkAbove { link: String, anchor: ui::skin::Rect },
    RentConfirmation(crate::session::rent::RentOrder),
    WiredMenu(crate::modules::game_wired::menu::MenuLink),
    UseHabbicon { room_index: i32, habbicon_id: i32 },
    WiredMenuButtonChanged,
    WiredStyleChanged,
    WiredEditorReset,
    OpenAvatarEditor,
    OpenAvatarSwitcher,
    AlertOfPlugin(Box<(crate::additions::Speaker, super::Alert)>),
    OpenAvatarEffects,
    OpenOwnProfile,
    EditFurniClothes(crate::modules::game_avatar::editor::clothes::FurniClothes),
    OpenFloorPlanEditor,
    DrawFloor(Box<crate::modules::game_floor_plan::draft::Drawing>),
    SaveFloor,
    OpenChooser(crate::modules::game_room::chooser::Kind),
    StartNameChange,
    ClothingFurniUsed { furni_id: i32 },
    FurniWidget { furni_id: i32, widget: FurniWidget },
    PresentOpening { furni_id: i32 },
    GiveGift { receiver: Option<String> },
    PurchasePlaced(crate::scene::placement::PurchaseSpot),
    FurnidataUpdated,
    ChangeLanguage(String),
    LanguageChanged,
    VariablesChanged,
    PlaceOwnedItem(OwnedItem),
    PlaceOwnedSeries(i32),
    ShowOwnedItem(OwnedItem),
    PetUpdateRequested { pet_id: i32 },
    Pet(crate::modules::game_pet::PetRequest),
    ConfigureBotSkill { bot_id: i32, skill: i32, at: (i32, i32) },
    PetTraining { open: bool },
    SendChat(String),
    Speak(crate::modules::game_chat::Speech),
    ClearChat(crate::modules::game_chat::Cleared),
    Complete { backward: bool },
    Completing(crate::modules::game_chat::commands::Completions),
    StartRoomCreation,
    GroupCreated { group_id: i32 },
    OpenGroupMembers { group_id: i32 },
    InviteFriendsToGroup { group_id: i32, group_name: String },
    ShowGroupBadgeInfo { group_id: i32 },
    EditRoomSettings { flat_id: i32, group_id: i32 },
    RequestEffects,
    SelectAvatarEffect(i32),
    Addition(crate::additions::AdditionUse),
}

impl Event {
    pub fn ends_room(&self) -> bool {
        matches!(self, Self::RoomLeft | Self::RoomEntered { .. } | Self::RoomSessionStarted { .. })
    }

    pub fn is_pointer(&self) -> bool {
        matches!(
            self,
            Self::Press { .. }
                | Self::Click { .. }
                | Self::RightClick { .. }
                | Self::MiddlePress { .. }
                | Self::MiddleRelease
                | Self::DoubleClick { .. }
                | Self::Release { .. }
                | Self::Hover { .. }
                | Self::Wheel { .. }
                | Self::Drag { .. }
                | Self::Zoom { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomAdExtension {
    pub name: String,
    pub description: String,
    pub room_name: String,
    pub expires_ms: f64,
    pub category_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptOut {
    Ask,
    Dismiss,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraOrigin {
    Toolbar,
    RoomTool,
    Chat,
    WallPhoto,
    EffectEditorCancel,
    PhotoPurchaseCancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendListAction {
    Toggle,
    OpenSearch,
    AcceptRequest(i32),
    DeclineRequest(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessengerAction {
    Start(i32),
    Toggle,
    Close(i32),
}

#[derive(Debug, Clone)]
pub struct Flight {
    pub icon: ToolbarIcon,
    pub from: (i32, i32),
    pub image: Vec<render::Quad>,
}
