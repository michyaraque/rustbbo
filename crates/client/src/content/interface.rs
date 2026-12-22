use ahash::AHashMap;
use ui::expand::Templates;
use ui::layout::Layout;
use ui::paint::Theme;
use ui::skin::{Descriptions, Skin};

use super::bundle::Bundle;
use super::feature_layouts::{
    AchievementLayouts, CatalogLayouts, DoorbellLayouts, FriendListLayouts, GroupLayouts, MessengerLayouts, QuestLayouts, RoomToolsLayouts,
    WiredStyleLayouts, WiredUiLayouts,
};
use super::help::{HelpLayouts, NotificationLayouts};
use super::layouts::PagesLayouts;
use super::sprites::{Sprite, Sprites};

const IMAGE_LIBRARY_REF: &str = "${image.library.url}";
const QUESTING_LIBRARY_REF: &str = "${image.library.questing.url}";

pub struct Skinning {
    pub descriptions: Descriptions,
    pub templates: Templates,
    pub skins: AHashMap<Box<str>, Skin>,
}

pub trait LayoutSource {
    fn skinning(&self, window_manager: &Bundle) -> Result<Skinning, String>;
    fn layout(&self, bundle: &Bundle, name: &str, descriptions: &Descriptions, templates: &Templates) -> Result<Layout, String>;
}

pub struct UiContent {
    pub theme: Theme,
    pub templates: Templates,
    pub skins: AHashMap<Box<str>, Skin>,
    pub(super) bundles: Vec<Bundle>,
    pub games: std::sync::OnceLock<Vec<Bundle>>,
    pub(super) sprites: Sprites,
    pub(super) image_library: String,
    pub(super) questing_library: String,
    pub chat_input: Layout,
    pub own_avatar_menu: Layout,
    pub avatar_menu: Layout,
    pub avatar_info: Layout,
    pub usable_menu: Layout,
    pub minimized_menu: Layout,
    pub guild_furni_menu: Layout,
    pub wired_context_menu: Layout,
    pub use_product_frame: Layout,
    pub clothing_confirmation: Layout,
    pub furni_view: Layout,
    pub furniture_label: Layout,
    pub furniture_label_settings: Layout,
    pub area_hide: Layout,
    pub doorbell: DoorbellLayouts,
    pub stickie: Layout,
    pub user_view: Layout,
    pub bottom_border: Layout,
    pub bottom_bar: Layout,
    pub me_menu: Layout,
    pub prog_menu: Layout,
    pub friend_bar: Layout,
    pub friend_tab: Layout,
    pub find_tab: Layout,
    pub friend_controls: Layout,
    pub hotel_view: Layout,
    pub landing: crate::content::layouts::LandingLayouts,
    pub friend_facebook: Layout,
    pub purse: Layout,
    pub purse_seasonal: Layout,
    pub unseen_counter: Layout,
    pub room_tools: RoomToolsLayouts,
    pub event_info: Layout,
    pub navigator: Layout,
    pub inventory: Layout,
    pub inventory_thumb: Layout,
    pub inventory_trading: [Layout; 3],
    pub selling: crate::content::layouts::SellingLayouts,
    pub room_info: Layout,
    pub room_tag: Layout,
    pub room_property: Layout,
    pub catalog: CatalogLayouts,
    pub quests: QuestLayouts,
    pub groups: GroupLayouts,
    pub alert: Layout,
    pub confirm: Layout,
    pub simple_alert: Layout,
    pub style_menu: Layout,
    pub style_cell: Layout,
    pub font_cell: Layout,
    pub achievements: AchievementLayouts,
    pub wired_styles: WiredStyleLayouts,
    pub wired_ui: WiredUiLayouts,
    pub wired_value_icons: Layout,
    pub wired_scroll_list: Layout,
    pub hierarchical_dropdown: Layout,
    pub wired_menu: crate::content::layouts::WiredMenuLayouts,
    pub table: Layout,
    pub chooser: crate::content::layouts::ChooserLayouts,
    pub wired_link: crate::content::layouts::WiredLinkLayouts,
    pub cinematic: crate::content::layouts::CinematicLayouts,
    pub chests: crate::content::layouts::ChestLayouts,
    pub friend_list: FriendListLayouts,
    pub messenger: MessengerLayouts,
    pub room_settings: crate::content::layouts::RoomSettingsLayouts,
    pub create_room: crate::content::layouts::CreateRoomLayouts,
    pub offers: crate::content::layouts::OfferLayouts,
    pub notifications: NotificationLayouts,
    pub help: HelpLayouts,
    pub avatar_editor: crate::content::layouts::AvatarEditorLayouts,
    pub habbicons: crate::content::layouts::HabbiconLayouts,
    pub pages: PagesLayouts,
    pub floor_plan: crate::content::layouts::FloorPlanLayouts,
    pub badge_leaderboard: Layout,
    pub name_change: crate::content::layouts::NameChangeLayouts,
    pub pets: crate::content::pets::PetLayouts,
    pub group_manage: crate::content::layouts::GroupManageLayouts,
    pub effects: crate::content::layouts::EffectsLayouts,
    pub club: crate::content::club::ClubLayouts,
    pub camera: crate::content::layouts::CameraLayouts,
    pub product_icon: Layout,
    pub daily_tasks: crate::content::layouts::DailyTaskLayouts,
    pub reward_track: crate::content::layouts::RewardTrackLayouts,
    pub forums: crate::content::layouts::ForumLayouts,
    pub gifts: crate::content::layouts::GiftLayouts,
    pub mystery_box: crate::content::layouts::MysteryBoxLayouts,
    pub furni_dialogs: crate::content::furni_dialogs::FurniDialogLayouts,
    pub crackable_view: Layout,
}

impl UiContent {
    pub fn sprite(&self, name: &str) -> Option<&Sprite> {
        self.sprites.get(name)
    }

    pub fn url(&self, name: &str) -> Option<String> {
        if name.starts_with("http://") || name.starts_with("https://") {
            return Some(name.to_string());
        }
        if name.starts_with("//") {
            return Some(format!("https:{name}"));
        }
        let library = |root: &str, path: &str| format!("{}/{}", root.trim_end_matches('/'), path.trim_start_matches('/'));
        if let Some(path) = name.strip_prefix(QUESTING_LIBRARY_REF) {
            return Some(library(&self.questing_library, path));
        }
        match name.strip_prefix(IMAGE_LIBRARY_REF) {
            Some(path) => Some(library(&self.image_library, path)),
            None => self.bundles.iter().chain(self.games.get().into_iter().flatten()).find_map(|b| b.url(name)),
        }
    }
}
