use std::path::PathBuf;
use std::sync::Arc;

use assets::gamedata::Gamedata;
use framework::{Host, Manifest};
use platform::socket::Endpoint;
use proto::protocol::Protocol;
use proto::session::Credentials;
use render::{DrawList, TexRect};

use ui::edit::{Editor, FieldLayout, Key, Modifiers as EditModifiers, Outcome, Rules, Selection};

use crate::content::ClientContent;
use crate::windows::editing::FieldId;
use crate::engine::assets::AssetStore;
use crate::engine::pick::{Hits, Target};
use crate::engine::text::TextCache;
use crate::modules::game_avatar::Units;
use crate::modules::game_furni::FurniRegistry;
use crate::modules::game_furni::widget::{FurniWidget, OwnedItem};
use crate::modules::game_room::RoomView;
use crate::modules::game_settings::Preferences;
use crate::modules::game_sound::{MusicEvent, SoundRequest, SoundStatus};
use crate::session::notification::{HelpRequest, Notification, NotificationId};
use crate::scene::painter::Painter;

pub struct Client;

impl Host for Client {
    type State = State;
    type Event = Event;
    type Output = Frame;

    fn shows(state: &State, module: &Manifest) -> bool {
        !state.snow_war.takes_screen() || crate::modules::game_snowwar::is_shown_in_game(module.name)
    }

    fn hears(state: &State, module: &Manifest, event: &Event) -> bool {
        !state.snow_war.takes_screen() || !event.is_pointer() || crate::modules::game_snowwar::is_touched_in_game(module.name)
    }
}

pub type Ctx<'a> = framework::Ctx<'a, Client>;
pub type Modules = framework::Modules<Client>;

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
    HighScoreDisplay { id: i32, show: bool },
    HotelViewReady,
    OnboardingFinished,
    Press { x: f32, y: f32 },
    Click { x: f32, y: f32 },
    RightClick { x: f32, y: f32 },
    DoubleClick { x: f32, y: f32 },
    Release { x: f32, y: f32 },
    Hover { x: f32, y: f32 },
    Wheel { steps: i32, x: f32, y: f32 },
    KeyDown { code: i32 },
    KeyUp { code: i32 },
    Zoom { level: i32 },
    MirrorRoom,
    ShakeRoom,
    TakeScreenshot(crate::scene::screenshot::Options),
    LocalChat(proto::messages::Chat),
    Drag { dx: f32, dy: f32 },
    Text { line: String, shift: bool },
    Submit { focus: Focus },
    FocusNext { owner: &'static str, field: &'static str, backward: bool },
    Cancel { focus: Focus },
    Toolbar(ToolbarIcon),
    ToggleCamera(CameraOrigin),
    OpenWallPhoto { id: i32 },
    OpenInventoryPhoto { type_id: i32, data: String },
    Progression(ProgressionItem),
    OpenCatalogPage(String),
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
    Dimmer(crate::scene::room_tint::DimmerEvent),
    OpenCatalogOffer { offer_id: i32 },
    OpenBuilderCatalogOffer { offer_id: i32 },
    ToggleBuilderCatalog,
    Recycler(crate::session::recycler::RecyclerEvent),
    BuyCollectible(Box<crate::collectibles::purchase::CollectiblePurchase>),
    ClubChanged,
    ShowClubBenefits,
    EarningsIndicator(bool),
    ClientLink(String),
    Moderation(crate::modules::game_moderation::ModerationEvent),
    BadgeGranted(proto::messages::Badge),
    ClientLinkAbove { link: String, anchor: ui::skin::Rect },
    RentConfirmation(crate::session::rent::RentOrder),
    WiredMenu(crate::modules::game_wired::menu::MenuLink),
    UseHabbicon { room_index: i32, habbicon_id: i32 },
    WiredMenuButtonChanged,
    WiredEditorReset,
    OpenAvatarEditor,
    OpenAvatarEffects,
    EditFurniClothes(crate::modules::game_avatar::editor::clothes::FurniClothes),
    OpenFloorPlanEditor,
    OpenChooser(crate::modules::game_room::chooser::Kind),
    StartNameChange,
    ClothingFurniUsed { furni_id: i32 },
    FurniWidget { furni_id: i32, widget: FurniWidget },
    PresentOpening { furni_id: i32 },
    GiveGift { receiver: Option<String> },
    PurchasePlaced(crate::scene::placement::PurchaseSpot),
    FurnidataUpdated,
    PlaceOwnedItem(OwnedItem),
    ShowOwnedItem(OwnedItem),
    PetUpdateRequested { pet_id: i32 },
    Pet(crate::modules::game_pet::PetRequest),
    ConfigureBotSkill { bot_id: i32, skill: i32, at: (i32, i32) },
    PetTraining { open: bool },
    SendChat(String),
    StartRoomCreation,
    GroupCreated { group_id: i32 },
    OpenGroupMembers { group_id: i32 },
    InviteFriendsToGroup { group_id: i32, group_name: String },
    ShowGroupBadgeInfo { group_id: i32 },
    EditRoomSettings { flat_id: i32, group_id: i32 },
    RequestEffects,
    SelectAvatarEffect(i32),
}

impl Event {
    pub fn is_pointer(&self) -> bool {
        matches!(
            self,
            Self::Press { .. }
                | Self::Click { .. }
                | Self::RightClick { .. }
                | Self::DoubleClick { .. }
                | Self::Release { .. }
                | Self::Hover { .. }
                | Self::Wheel { .. }
                | Self::Drag { .. }
                | Self::Zoom { .. }
        )
    }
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
}

pub const FRANK: &str = "illumina_alert_illustrations_frank_neutral_png";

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub ticket: Option<String>,
    pub hotel: Option<String>,
    pub fingerprint: Option<String>,
    pub variables: Vec<String>,
    pub gamedata: String,
    pub client_assets: String,
    pub demo: bool,
    pub ask_ticket: bool,
    pub stats: bool,
    pub cache_dir: Option<PathBuf>,
}

pub enum NetCommand {
    Connect { endpoint: Endpoint, protocol: Arc<Protocol>, credentials: Credentials },
    Disconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    Offline,
    Connecting,
    Handshaking,
    Online,
}

#[derive(Default)]
pub struct Net {
    pub commands: Vec<NetCommand>,
    pub link: Link,
    pub account_id: i32,
    pub login_actions: proto::messages::LoginActions,
    pub latency_ms: Option<u32>,
    pub hotel: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f64,
    pub length: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub zoom: u32,
    pub native_zoom: u32,
    pub window: (u32, u32),
    pub room_zoom: u32,
    pub room_scale: f32,
    pub room_level: i32,
    pub mirrored: bool,
    pub white: TexRect,
    pub pan: [f32; 2],
    pub camera: [f32; 2],
    pub focused: bool,
    pub monitor: Option<(u32, u32)>,
    pub refresh_hz: Option<u32>,
    pub frame_rate: Option<u32>,
    pub mouse_hidden: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            zoom: 1,
            native_zoom: 1,
            window: (0, 0),
            room_zoom: 1,
            room_scale: 1.0,
            room_level: NORMAL_ROOM_LEVEL,
            mirrored: false,
            white: TexRect::default(),
            pan: [0.0, 0.0],
            camera: [0.0, 0.0],
            focused: true,
            monitor: None,
            refresh_hz: None,
            frame_rate: None,
            mouse_hidden: false,
        }
    }
}

pub const ROOM_ZOOM_SCALES: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
pub const MAX_ROOM_LEVEL: i32 = ROOM_ZOOM_SCALES.len() as i32 - 1;
pub const NORMAL_ROOM_LEVEL: i32 = 1;

const DEFAULT_RESOLUTION: (i32, i32) = (1920, 1080);

impl Screen {
    pub fn resolution(&self) -> (i32, i32) {
        let zoom = self.zoom.max(1);
        self.monitor.map_or(DEFAULT_RESOLUTION, |(w, h)| ((w / zoom) as i32, (h / zoom) as i32))
    }

    pub fn set_room_level(&mut self, level: i32) {
        self.room_level = level.clamp(0, MAX_ROOM_LEVEL);
        self.set_room_scale(ROOM_ZOOM_SCALES[self.room_level as usize]);
    }

    pub fn set_room_scale(&mut self, scale: f32) {
        self.room_scale = scale;
        self.room_zoom = (scale as u32).max(1);
    }

    pub fn room_factor(&self) -> f32 {
        if self.mirrored { -self.room_scale } else { self.room_scale }
    }

    pub fn mirror(&mut self) {
        self.mirrored = !self.mirrored;
        self.pan = self.pan.map(|v| -v);
    }

    pub fn on_screen(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let ([cx, cy], factor) = (self.center().map(f64::from), f64::from(self.room_factor()));
        (cx + x * factor, cy + y * factor)
    }

    pub fn span_on_screen(&self, (from, to): (f64, f64)) -> Span {
        let factor = f64::from(self.room_factor());
        Span { start: (from * factor).min(to * factor), length: (to - from) * factor.abs() }
    }

    pub fn place_camera(&mut self, shake: [f32; 2]) {
        self.camera = [(self.pan[0] + shake[0]).round(), (self.pan[1] + shake[1]).round()];
    }

    pub fn scale_about_center(&mut self, scale: f32) {
        let factor = scale / self.room_scale;
        self.pan = self.pan.map(|v| v * factor);
        self.set_room_scale(scale);
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width as i32, self.height as i32)
    }

    pub fn extent(&self) -> [f32; 2] {
        [self.width as f32, self.height as f32]
    }

    pub fn center(&self) -> [f32; 2] {
        [((self.width / 2) as f32 + self.camera[0]).round(), ((self.height / 2) as f32 + self.camera[1]).round()]
    }

    pub fn unzoom(&self, x: f32, y: f32) -> (f32, f32) {
        let c = self.center();
        let z = self.room_factor();
        (c[0] + (x - c[0]) / z, c[1] + (y - c[1]) / z)
    }

    pub fn room_point(&self, x: f32, y: f32) -> (f64, f64) {
        let c = self.center();
        let z = self.room_factor();
        (((x - c[0]) / z) as f64, ((y - c[1]) / z) as f64)
    }

    pub fn logical(&self, physical: (f32, f32)) -> (f32, f32) {
        let z = self.zoom.max(1) as f32;
        ((physical.0 / z).floor(), (physical.1 / z).floor())
    }
}

#[derive(Clone)]
pub struct Boot {
    pub protocol: Arc<Protocol>,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
}

pub struct State {
    pub settings: Settings,
    pub net: Net,
    pub screen: Screen,
    pub assets: AssetStore,
    pub boot: Option<Boot>,
    pub views: crate::views::Views,
    pub item_overlays: Option<Arc<crate::imaging::item_overlay::Overlays>>,
    pub local_server: Option<String>,
    pub room: Option<RoomView>,
    pub units: Units,
    pub text: TextCache,
    pub input: String,
    pub input_selection: Selection,
    pub stats: Stats,
    pub options: crate::engine::options::Options,
    pub updates: crate::modules::client_update::Updater,
    pub binding: Option<crate::engine::keybinds::Shortcut>,
    pub hits: Hits,
    pub selected: Option<Target>,
    pub ui: ui::window::Frame,
    pub me: Option<Me>,
    pub furni: FurniRegistry,
    pub furni_filters: FurniFilters,
    pub holder_highlights: crate::scene::holder_highlight::HolderHighlights,
    pub chooser: crate::scene::chooser_highlight::ChooserHighlight,
    pub wired_effects: crate::wired::effects::WiredEffects,
    pub cinematic: crate::wired::cinematic::Cinematic,
    pub spectator: crate::session::spectator::Spectator,
    pub spotlight: crate::widgets::spotlight::Spotlight,
    pub wired_environment: proto::messages::WiredEnvironment,
    pub wired_clicks: crate::wired::clicks::WiredClicks,
    pub wired_style: crate::modules::game_wired::style::StyleKind,
    pub compositions: crate::engine::compose::Compositions,
    pub capture: crate::scene::capture::RoomCapture,
    pub furni_labels: crate::modules::game_furni::furni_labels::FurniLabels,
    pub area_selection: crate::scene::area_selection::AreaSelection,
    pub wired_permissions: WiredPermissions,
    pub placing: Option<Placement>,
    pub placing_unit: Option<PlacingUnit>,
    pub purchase_class: String,
    pub purchase_ghost: Option<crate::scene::placement::PurchaseGhost>,
    pub menus_minimized: bool,
    pub social: crate::session::social::Social,
    pub hud: HudLayout,
    pub focus: Option<Focus>,
    pub loading: Loading,
    pub chat_style: ChatStyleState,
    pub modifiers: Modifiers,
    pub hover_tile: Option<(i32, i32)>,
    pub hover_wall: Option<room::scene::WallSpot>,
    pub pointer_captured: bool,
    pub extensions: crate::engine::extensions::Extensions,
    pub sound: SoundStatus,
    pub preferences: Preferences,
    pub hotel: crate::session::hotel::HotelStatus,
    pub phone: crate::session::phone::PhoneVerification,
    pub friends: ahash::AHashMap<i32, proto::messages::Friend>,
    pub wallet: crate::session::wallet::Wallet,
    pub unseen: crate::session::unseen::UnseenItems,
    pub pending: crate::session::pending::Pending,
    pub owned_furni: crate::session::owned_furni::OwnedFurni,
    pub recycling: crate::session::recycler::Recycling,
    pub habbicons: crate::habbicons::Habbicons,
    pub stacked_additions: crate::scene::stacked_additions::StackedAdditions,
    pub chat_block: crate::chat::block::ChatBlock,
    pub sent_lines: crate::chat::lag::SentLines,
    pub exit: Option<Exit>,
    pub raise_window: bool,
    pub clipboard: Option<String>,
    pub leaderboard_edit: Option<crate::modules::game_wired::leaderboard_edit::LeaderboardEdit>,
    pub wired_variables: crate::modules::game_wired::variables::Synchronizer,
    pub wired_variable_history: crate::modules::game_wired::varpick::History,
    pub variable_fx_assets: Option<std::rc::Rc<crate::modules::game_wired::variable_fx::assets::FxAssets>>,
    pub avatar_effects: crate::modules::game_avatar::avatar_effects::AvatarEffects,
    pub moderation: crate::modules::game_moderation::state::ModerationState,
    pub builders_club: crate::session::builders_club::BuildersClub,
    pub snow_war: crate::modules::game_snowwar::SnowWar,
    pub club: crate::session::club::Club,
    pub translation: crate::modules::game_chat::translate::engine::Translation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Login,
}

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

#[derive(Debug, Default)]
pub struct FurniFilters {
    pub floor: ahash::AHashMap<i32, &'static render::Filter>,
    pub wall: ahash::AHashMap<i32, &'static render::Filter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacingUnit {
    pub kind: proto::messages::UnitKind,
    pub figure: String,
    pub posture: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Move(i32),
    MoveWall(i32),
    MoveUnit(i32),
    Inventory { item: i32, type_id: i32, wall: bool, extra: i32 },
    Pet(i32),
    Bot(i32),
    Builder { offer_id: i32, type_id: i32, wall: bool },
    Purchase { offer_id: i32, type_id: i32, wall: bool },
    PurchaseSurface(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insert {
    pub id: i32,
    pub type_id: i32,
    pub wall: bool,
    pub extra: i32,
}

impl Placement {
    pub fn insert(self) -> Option<Insert> {
        match self {
            Self::Inventory { item, type_id, wall, extra } => Some(Insert { id: item, type_id, wall, extra }),
            Self::Builder { offer_id, type_id, wall } | Self::Purchase { offer_id, type_id, wall } => Some(Insert { id: -offer_id, type_id, wall, extra: 0 }),
            _ => None,
        }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    Edit,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focus {
    pub owner: &'static str,
    pub field: &'static str,
    pub text: String,
    pub selection: Selection,
    pub tabbed: bool,
    pub access: Access,
}

pub fn tab_next(order: &[&'static str], current: &str, backward: bool) -> Option<&'static str> {
    let at = order.iter().position(|f| *f == current)?;
    match backward {
        true => at.checked_sub(1).map(|i| order[i]),
        false => order.get(at + 1).copied(),
    }
}

impl Focus {
    pub fn new(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        let text = text.into();
        let selection = Selection::at(text.chars().count());
        Self { owner, field, text, selection, tabbed: false, access: Access::Edit }
    }

    pub fn tabbed(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        let text = text.into();
        let selection = Selection::range(0, text.chars().count());
        Self { owner, field, text, selection, tabbed: true, access: Access::Edit }
    }

    pub fn reading(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        Self { access: Access::Read, ..Self::new(owner, field, text) }
    }

    pub fn is(&self, owner: &str, field: &str) -> bool {
        self.owner == owner && self.field == field
    }

    pub fn insert(&mut self, text: &str) {
        let rules = Rules { multiline: true, ..Rules::default() };
        Editor { text: &mut self.text, selection: &mut self.selection, rules: &rules, layout: &FieldLayout::default() }.insert(text);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Loading {
    pub text: String,
    pub done: usize,
    pub total: usize,
    pub visible: bool,
}

const LOADING_START: &str = "Starting";

impl Loading {
    pub fn begin(&mut self, total: usize) {
        *self = Self { text: LOADING_START.into(), done: 0, total, visible: true };
    }

    pub fn step(&mut self, text: String) {
        self.done = (self.done + 1).min(self.total);
        self.text = text;
    }

    pub fn finish(&mut self) {
        self.done = self.total;
        self.visible = false;
    }

    pub fn progress(&self) -> f32 {
        (self.done as f32 / self.total.max(1) as f32).min(1.0)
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
    pub chat_top: Option<i32>,
    pub chat_reminder: Option<ui::skin::Rect>,
}

#[derive(Debug, Clone, Default)]
pub struct Me {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub club_level: i32,
    pub security_level: i32,
    pub ambassador: bool,
    pub motto: String,
    pub real_name: String,
    pub respect_left: i32,
    pub respect_replenishes_left: i32,
    pub max_respect_per_day: i32,
    pub name_change_allowed: bool,
    pub account_safety_locked: bool,
    pub pet_respect_left: i32,
}

const CLUB: i32 = 1;
const EMPLOYEE: i32 = 4;

impl Me {
    pub fn replenish_respect(&mut self) {
        self.respect_replenishes_left -= 1;
        self.respect_left = self.max_respect_per_day;
    }

    pub fn has_vip(&self) -> bool {
        self.club_level >= 2
    }

    pub fn has_club(&self) -> bool {
        self.club_level >= CLUB
    }

    pub fn is_employee(&self) -> bool {
        self.security_level >= EMPLOYEE
    }
}

#[derive(Debug, Clone)]
pub struct ChatStyleState {
    pub preferred: i32,
    pub font_mode: i32,
    pub chosen: Option<i32>,
    pub nft: Vec<i32>,
    pub purchasable: Vec<i32>,
}

impl Default for ChatStyleState {
    fn default() -> Self {
        Self { preferred: DEFAULT_CHAT_STYLE, font_mode: 0, chosen: None, nft: Vec::new(), purchasable: Vec::new() }
    }
}

const DEFAULT_CHAT_STYLE: i32 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WiredPermissions {
    pub can_modify: bool,
    pub can_read: bool,
}

const EVERYBODY_MAY_USE: i32 = 2;

impl State {
    pub fn is_play_testing(&self) -> bool {
        self.preferences.wired.play_test
    }

    pub fn controller_level(&self) -> i32 {
        if self.is_play_testing() { 0 } else { self.room.as_ref().map_or(0, |room| room.rights.granted_level) }
    }

    pub fn has_free_furni_movements(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.free_furni_movements)
    }

    pub fn may_modify_objects(&self) -> bool {
        !self.is_play_testing() || self.has_free_furni_movements()
    }

    pub fn may_change_state(&self, target: Target) -> bool {
        let policy = match target {
            Target::Furni(id) => self.furni.floor.get(&id).map(|furni| furni.object.usage_policy),
            Target::WallItem(id) => self.furni.wall.get(&id).map(|item| item.usage_policy),
            Target::Unit(_) => None,
        };
        self.may_modify_objects() || policy.unwrap_or(0) >= EVERYBODY_MAY_USE
    }

    fn room_owner_or_staff(&self) -> bool {
        let owner = self.room.as_ref().is_some_and(|r| r.rights.owner);
        let staff = self.me.as_ref().is_some_and(|m| m.is_employee());
        owner || staff
    }

    pub fn wired_read(&self) -> bool {
        self.room_owner_or_staff() || self.wired_permissions.can_read
    }

    pub fn wired_write(&self) -> bool {
        self.room_owner_or_staff() || self.wired_permissions.can_modify
    }

    pub fn shows_chat_input(&self) -> bool {
        self.cinematic.shows_chat_input() && !self.spectator.is_watching()
    }

    pub fn is_decorating(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.decorating)
    }

    pub fn is_playing_game(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.playing_game)
    }

    pub fn clickable(&self, target: Target) -> bool {
        self.cinematic.clickable(target) && self.wired_clicks.clickable(target)
    }

    pub fn editing(&mut self) -> (&mut String, &mut Selection) {
        match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        }
    }

    pub fn editing_field(&self) -> FieldId {
        self.focus.as_ref().map_or(FieldId::Chat, |f| FieldId::Focus(f.owner, f.field))
    }

    fn is_reading(&self) -> bool {
        self.focus.as_ref().is_some_and(|focus| focus.access == Access::Read)
    }

    pub fn type_text(&mut self, typed: &str) -> bool {
        if self.is_reading() {
            return false;
        }
        let field = &self.text.field;
        let (text, selection) = match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        };
        Editor { text, selection, rules: &field.rules, layout: &field.layout }.insert(typed)
    }

    pub fn edit(&mut self, key: Key, modifiers: EditModifiers) -> Outcome {
        if key.changes_text() && self.is_reading() {
            return Outcome::default();
        }
        let field = &self.text.field;
        let (text, selection) = match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        };
        Editor { text, selection, rules: &field.rules, layout: &field.layout }.key(key, modifiers)
    }

    pub fn pans_with_a_press(&self) -> bool {
        self.modifiers.none()
            && !self.pointer_captured
            && !self.is_decorating()
            && !self.snow_war.is_in_arena()
            && self.area_selection.phase() != crate::scene::area_selection::Phase::Selecting
    }

    pub fn over_ui(&self, x: f32, y: f32) -> bool {
        self.ui.covers(x as i32, y as i32)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub fps: f32,
    pub frame_ms: f32,
    pub quads: usize,
    pub draw_calls: usize,
    pub atlas_bytes: u64,
    pub atlas_pages: usize,
    pub gpu_ms: Option<f32>,
    pub gpu_memory: Option<u64>,
    pub adapter: String,
    pub phases: [f32; Phase::ALL.len()],
    pub last_phases: [f32; Phase::ALL.len()],
    pub top_modules: [(&'static str, f32); TOP_MODULES],
}

pub const TOP_MODULES: usize = 5;
const PHASE_SMOOTHING: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Network,
    Assets,
    Update,
    Draw,
    Compose,
    Render,
    Acquire,
}

impl Phase {
    pub const ALL: [Phase; 7] = [Phase::Network, Phase::Assets, Phase::Update, Phase::Draw, Phase::Compose, Phase::Render, Phase::Acquire];

    pub fn label(self) -> &'static str {
        match self {
            Phase::Network => "net",
            Phase::Assets => "assets",
            Phase::Update => "update",
            Phase::Draw => "draw",
            Phase::Compose => "compose",
            Phase::Render => "render",
            Phase::Acquire => "acquire",
        }
    }
}

impl Stats {
    pub fn record(&mut self, phase: Phase, start: platform::clock::Instant) {
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        self.last_phases[phase as usize] = ms;
        let slot = &mut self.phases[phase as usize];
        *slot += (ms - *slot) * PHASE_SMOOTHING;
    }

    pub fn rank_modules<'a>(&mut self, costs: impl Iterator<Item = (&'static str, f32)> + 'a) {
        self.top_modules = [("", 0.0); TOP_MODULES];
        for (name, cost) in costs {
            if let Some(i) = self.top_modules.iter().position(|&(_, c)| cost > c) {
                self.top_modules.copy_within(i..TOP_MODULES - 1, i + 1);
                self.top_modules[i] = (name, cost);
            }
        }
    }
}

#[derive(Default)]
pub struct Frame {
    pub painter: Painter,
    pub overlay: DrawList,
}

impl Frame {
    pub fn clear(&mut self) {
        self.painter.clear();
        self.overlay.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_moves_through_the_order_and_stops_at_its_ends() {
        let order = ["a", "b", "c"];
        assert_eq!(tab_next(&order, "a", false), Some("b"));
        assert_eq!(tab_next(&order, "c", false), None);
        assert_eq!(tab_next(&order, "b", true), Some("a"));
        assert_eq!(tab_next(&order, "a", true), None);
        assert_eq!(tab_next(&order, "x", false), None);
    }

    #[test]
    fn tabbed_focus_selects_the_whole_text() {
        let focus = Focus::tabbed("o", "f", "héllo");
        assert_eq!((focus.selection, focus.tabbed), (Selection::range(0, 5), true));
    }

    #[test]
    fn room_levels_follow_the_reference_scales() {
        let mut screen = Screen::default();
        for (level, zoom, scale) in [(0, 1, 0.5), (1, 1, 1.0), (2, 2, 2.0), (5, 16, 16.0), (9, 16, 16.0), (-3, 1, 0.5)] {
            screen.set_room_level(level);
            assert_eq!((screen.room_zoom, screen.room_scale), (zoom, scale), "level {level}");
        }
    }

    #[test]
    fn a_mirrored_room_turns_around_the_middle_of_the_screen() {
        let mut screen = Screen { width: 800, height: 600, pan: [30.0, -20.0], ..Screen::default() };
        screen.set_room_level(2);
        screen.place_camera([0.0, 0.0]);
        let (x, y) = screen.on_screen((50.0, 10.0));
        screen.mirror();
        screen.place_camera([0.0, 0.0]);
        assert_eq!(screen.on_screen((50.0, 10.0)), (800.0 - x, 600.0 - y));
        assert_eq!(screen.room_point(800.0 - x as f32, 600.0 - y as f32), (50.0, 10.0));
        assert_eq!(screen.span_on_screen((-90.0, 10.0)), Span { start: -20.0, length: 200.0 });
        screen.mirror();
        assert_eq!((screen.mirrored, screen.pan), (false, [30.0, -20.0]));
    }
}
