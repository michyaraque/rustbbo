pub mod club;
pub mod dates;
pub mod deferred;
pub mod laps;
pub mod furni_dialogs;
pub mod help;
pub mod layouts;
pub mod localization;
pub mod pet_names;
pub mod pets;
mod sprites;

use ahash::AHashMap;
use assets::fetch::Http;
use assets::gamedata::{Gamedata, Variables};
use assets::products::Products;
use avatar::actions::Actions;
use avatar::animation::Animations;
use avatar::compose::Inputs;
use avatar::effects::{EffectAnimation, EffectMap, Effects};
use avatar::figure::{FigureData, FigureMap};
use avatar::geometry::AvatarGeometry;
use platform::task;
use room::materials::{RoomAssets, RoomMaterials};
use ui::expand::Templates;
use ui::layout::Layout;
use ui::paint::Theme;
use ui::skin::{Descriptions, Skin};
use ui::text::TextStyles;

pub use crate::chat::skins::{BubbleSkin, ChatSkins, StyleFlags};
pub use self::sprites::{Sprite, Sprites};
use crate::engine::text::FontFace;
use crate::content::laps::Laps;
use crate::content::layouts::PagesLayouts;
use crate::content::help::{HELP_BUNDLE, HelpLayouts, NOTIFICATIONS_BUNDLE, NotificationLayouts};
use crate::views::{Library, ViewLayouts};
use serde::Deserialize;

pub const DEFAULT_CLIENT_ASSETS: &str = "https://images.habbo.com/habbo-clients/classic-js/prod/147_classic-js-0922c19fdb53/generated";
const GROUPS_BUNDLE: &str = "groups-com";
const ARCHIVE_PREFIX: &str = "habbo-";

#[derive(Deserialize)]
struct BundleEntry {
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct BundleAlias {
    name: String,
    #[serde(rename = "ref")]
    target: String,
    #[serde(default)]
    params: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
struct BundleMeta {
    #[serde(default)]
    aliases: Vec<BundleAlias>,
}

#[derive(Deserialize)]
struct BundleIndex {
    entries: Vec<BundleEntry>,
    #[serde(default)]
    meta: BundleMeta,
}

fn alias(files: &mut AHashMap<Box<str>, Box<str>>, aliases: impl Iterator<Item = (String, String)>) {
    for (name, target) in aliases {
        if let Some(file) = files.get(target.as_str()).cloned() {
            files.entry(name.into_boxed_str()).or_insert(file);
        }
    }
}

fn sprites<'a>(files: &AHashMap<Box<str>, Box<str>>, aliases: impl Iterator<Item = (&'a str, &'a str, &'a serde_json::Map<String, serde_json::Value>)>) -> Sprites {
    aliases
        .filter(|(name, ..)| !files.contains_key(*name))
        .filter_map(|(name, target, params)| Some((name.into(), Sprite::of_alias(target, params)?)))
        .collect()
}

pub struct Bundle {
    base: String,
    files: AHashMap<Box<str>, Box<str>>,
    sprites: Sprites,
}

impl Bundle {
    pub async fn load(http: &Http, root: &str, folder: &str) -> Result<Self, String> {
        let root = root.trim_end_matches('/');
        if root.starts_with("http") {
            return Self::archive(http, &format!("{root}/{ARCHIVE_PREFIX}{folder}.hab")).await;
        }
        let base = format!("file://{root}/{folder}");
        let index: BundleIndex =
            serde_json::from_str(&http.get_text(&format!("{base}/bundle.json")).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut files: AHashMap<Box<str>, Box<str>> =
            index.entries.into_iter().map(|e| (e.name.into_boxed_str(), e.file.into_boxed_str())).collect();
        let sprites = sprites(&files, index.meta.aliases.iter().map(|a| (a.name.as_str(), a.target.as_str(), &a.params)));
        alias(&mut files, index.meta.aliases.into_iter().filter(|a| a.params.is_empty()).map(|a| (a.name, a.target)));
        Ok(Self { base, files, sprites })
    }

    async fn archive(http: &Http, url: &str) -> Result<Self, String> {
        let archive = assets::hab::HabArchive::parse(http.get(url).await.map_err(|e| e.to_string())?).map_err(|e| format!("{url}: {e}"))?;
        let mut files: AHashMap<Box<str>, Box<str>> =
            archive.entries.iter().map(|e| (e.name.clone().into_boxed_str(), e.name.clone().into_boxed_str())).collect();
        alias(&mut files, archive.aliases.iter().filter(|a| a.is_rename()).map(|a| (a.name.clone(), a.target.clone())));
        let sprites = sprites(&files, archive.aliases.iter().map(|a| (a.name.as_str(), a.target.as_str(), &a.params)));
        http.mount(url, std::sync::Arc::new(archive));
        Ok(Self { base: url.to_string(), files, sprites })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn files(&self) -> &AHashMap<Box<str>, Box<str>> {
        &self.files
    }

    pub fn url(&self, name: &str) -> Option<String> {
        self.files.get(name).map(|f| format!("{}/{f}", self.base))
    }

    pub async fn text(&self, http: &Http, name: &str) -> Result<String, String> {
        let url = self.url(name).ok_or_else(|| format!("{name} missing from bundle"))?;
        http.get_text(&url).await.map_err(|e| e.to_string())
    }
}

pub struct AvatarContent {
    pub figure: FigureData,
    pub map: FigureMap,
    pub animations: Animations,
    pub actions: Actions,
    pub geometry: AvatarGeometry,
    pub effects: Effects,
    pub effect_map: EffectMap,
    pub render_lib: Bundle,
}

impl AvatarContent {
    pub fn inputs(&self) -> Inputs<'_> {
        self.inputs_with(&self.effects)
    }

    pub fn inputs_with<'a>(&'a self, effects: &'a Effects) -> Inputs<'a> {
        Inputs {
            data: &self.figure,
            map: &self.map,
            animations: &self.animations,
            actions: &self.actions,
            geometry: &self.geometry,
            effects,
            effect_map: &self.effect_map,
        }
    }
}

const ACTION_OFFSETS: [&str; 2] = ["lay", "swim"];

impl AvatarContent {
    pub async fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let figure_url = gamedata.figure_data_url().ok_or("gamedata has no figurepartlist_json")?;
        let mut figure = FigureData::parse_json(&http.get_text(figure_url).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let map_url = gamedata.figure_map_url().ok_or("no figure map url")?;
        let mut map = FigureMap::parse(&http.get_text(&map_url).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let lib = Bundle::load(http, root, "avatar-render-lib").await?;
        figure.add_built_in(&lib.text(http, "HabboAvatarFigure").await?).map_err(|e| e.to_string())?;
        figure.add_built_in(SNOW_SUITS).map_err(|e| e.to_string())?;
        let animations = Animations::parse(&lib.text(http, "HabboAvatarAnimation").await?).map_err(|e| e.to_string())?;
        let geometry = AvatarGeometry::parse(&lib.text(http, "HabboAvatarGeometry").await?).map_err(|e| e.to_string())?;
        let actions_url = gamedata.avatar_actions_url().ok_or("no avatar actions url")?;
        let actions_xml = http.get_text(&actions_url).await.map_err(|e| e.to_string())?;
        let mut actions = Actions::parse(&actions_xml, &lib.text(http, "HabboAvatarPartSets").await?).map_err(|e| e.to_string())?;
        for state in ACTION_OFFSETS {
            let xml = lib.text(http, &format!("action_offset_{state}")).await?;
            actions.add_offsets(state, &xml).map_err(|e| e.to_string())?;
        }
        let effect_map = match gamedata.effect_map_url() {
            Some(url) => match http.get_text(&url).await {
                Ok(xml) => EffectMap::parse(&xml, &mut map).map_err(|e| e.to_string())?,
                Err(e) => {
                    log::warn!("effect map: {e}");
                    EffectMap::default()
                }
            },
            None => EffectMap::default(),
        };
        let mut effects = Effects::default();
        for n in 1..=4 {
            let json = Include::json(http, root, &format!("Dance{n}")).await?;
            if let Some(dance) = EffectAnimation::parse(&json).map_err(|e| e.to_string())? {
                effects.register(dance);
            }
        }
        let gesture = lib.text(http, "dance_sixseven_animation").await?;
        effects.register(EffectAnimation::parse_xml(&gesture).map_err(|e| e.to_string())?);
        log::info!(
            "avatar data: {} sets, {} figure libraries, {} actions, {} effects mapped, {} dances",
            figure.set_count(),
            map.len(),
            actions.len(),
            effect_map.len(),
            effects.len()
        );
        Ok(Self { figure, map, animations, actions, geometry, effects, effect_map, render_lib: lib })
    }
}

pub struct Skinning {
    pub descriptions: Descriptions,
    pub templates: Templates,
    pub skins: AHashMap<Box<str>, Skin>,
}

pub trait LayoutSource {
    fn skinning(&self, window_manager: &Bundle) -> Result<Skinning, String>;
    fn layout(&self, bundle: &Bundle, name: &str, descriptions: &Descriptions, templates: &Templates) -> Result<Layout, String>;
}

const IMAGE_LIBRARY: &str = "image.library.url";
const IMAGE_LIBRARY_REF: &str = "${image.library.url}";
const QUESTING_LIBRARY: &str = "image.library.questing.url";
const QUESTING_LIBRARY_REF: &str = "${image.library.questing.url}";

pub struct DoorbellLayouts {
    pub visitor: Layout,
    pub alert: Layout,
    pub owner: Layout,
    pub entry: Layout,
}

pub struct WiredStyleLayouts {
    pub volter: Layout,
    pub illumina: Layout,
    pub volter_yellow: Layout,
    pub volter_blue: Layout,
    pub volter_green: Layout,
    pub ubuntu: Layout,
}

pub struct WiredUiLayouts {
    pub dialog: Layout,
    pub keyboard: Layout,
    pub cutscene: Layout,
    pub safety_warning: Layout,
}

pub struct AchievementLayouts {
    pub window: Layout,
    pub category: Layout,
    pub achievement: Layout,
    pub progress_bar: Layout,
}

pub struct CatalogLayouts {
    pub window: Layout,
    pub builder_window: Layout,
    pub builder_widget: Layout,
    pub page: Layout,
    pub front_page: Layout,
    pub product_view: Layout,
    pub item_grid: Layout,
    pub purchase: Layout,
    pub price_badge: Layout,
    pub price: Layout,
    pub grid_item: Layout,
    pub grid_item_single: Layout,
    pub grid_item_multi: Layout,
    pub confirmation: Layout,
    pub gift_wrapping: Layout,
    pub gift_palette_item: Layout,
    pub gift_suggestion: Layout,
    pub colour_grid: Layout,
    pub colour_cell: Layout,
    pub earnings: Layout,
    pub pages: Vec<(&'static str, Layout)>,
    pub market: crate::content::layouts::MarketplaceLayouts,
    pub club: crate::content::club::ClubPageLayouts,
}

pub struct QuestLayouts {
    pub list: Layout,
    pub entry: Layout,
    pub campaign: Layout,
    pub quest: Layout,
    pub arrows: Layout,
    pub campaign_completed: Layout,
    pub details: Layout,
    pub tracker: Layout,
    pub progress_bar: Layout,
    pub completed: Layout,
    pub next_timer: Layout,
}

pub struct GroupLayouts {
    pub info_window: Layout,
    pub info: Layout,
    pub room_info: Layout,
    pub members_window: Layout,
    pub member_entry: Layout,
    pub club_required: Layout,
    pub profile: Layout,
    pub profile_badge_details: Layout,
    pub group_entry: Layout,
    pub no_groups: Layout,
}

pub const CATALOG_PAGE_LAYOUTS: [&str; 24] = [
    "info_duckets",
    "info_loyalty",
    "info_rentables",
    "pets2",
    "pets3",
    "monkey",
    "recycler_info",
    "guild_frontpage",
    "single_bundle",
    "soundmachine",
    "spaces_new",
    "trophies",
    "roomads",
    "marketplace",
    "marketplace_own_items",
    "marketplace_private",
    "builders_club_frontpage",
    "builders_club_addons",
    "builders_club_loyalty",
    "recolorable_furniture",
    "club_buy",
    "vip_buy",
    "loyalty_vip_buy",
    "club_gifts",
];

pub struct FriendListLayouts {
    pub window: Layout,
    pub tab_content: Layout,
    pub friend_entry: Layout,
    pub friends_footer: Layout,
    pub requests_footer: Layout,
    pub search_footer: Layout,
    pub request_entry: Layout,
    pub search_entry: Layout,
    pub invite_confirm: Layout,
    pub pagelink: Layout,
    pub relationship_chooser: Layout,
}

pub struct RoomToolsLayouts {
    pub toolbar: Layout,
    pub history: Layout,
    pub history_item: Layout,
    pub share: Layout,
}

pub struct MessengerLayouts {
    pub window: Layout,
    pub chat_bubble: Layout,
    pub input: Layout,
    pub timestamp: Layout,
}

pub struct UiContent {
    pub theme: Theme,
    pub templates: Templates,
    pub skins: AHashMap<Box<str>, Skin>,
    bundles: Vec<Bundle>,
    pub games: std::sync::OnceLock<Vec<Bundle>>,
    sprites: Sprites,
    image_library: String,
    questing_library: String,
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

const LOADERS: usize = 8;
const INTERFACE_BUNDLES: [&str; 16] = [
    "window-manager-com",
    "room-ui-com",
    "toolbar-com",
    "friend-bar-com",
    "navigator-com",
    "new-navigator",
    "inventory-com",
    "catalog-com",
    "quest-engine-com",
    GROUPS_BUNDLE,
    "user-defined-room-events-com",
    "friend-list-com",
    "messenger-com",
    NOTIFICATIONS_BUNDLE,
    HELP_BUNDLE,
    crate::content::layouts::AVATAR_EDITOR_BUNDLE,
];

impl UiContent {
    pub async fn load(http: &Http, root: &str, variables: &Variables, source: &impl LayoutSource) -> Result<Self, String> {
        let mut laps = Laps::start();
        let loaded = task::gather(&INTERFACE_BUNDLES, LOADERS, async |name| Bundle::load(http, root, name).await).await;
        let mut bundles = loaded.into_iter().collect::<Result<Vec<_>, _>>()?;
        if bundles.len() != INTERFACE_BUNDLES.len() {
            return Err(format!("only {} of {} interface bundles loaded", bundles.len(), INTERFACE_BUNDLES.len()));
        }
        laps.lap("interface bundles");
        let Skinning { descriptions, templates, skins } = source.skinning(&bundles[0])?;
        let theme = Theme { descriptions, text: TextStyles::parse(&bundles[0].text(http, "text_styles_css").await?) };
        laps.lap("skins");
        let parse = |bundle: usize, name: &str| source.layout(&bundles[bundle], name, &theme.descriptions, &templates);
        let (chat_input, own_avatar_menu, furni_view) =
            (parse(1, "chatinput_window_new")?, parse(1, "own_avatar_menu")?, parse(1, "furni_view")?);
        let avatar_menu = parse(1, "avatar_menu_widget")?;
        let avatar_info = parse(1, "avatar_info_widget")?;
        let usable_menu = parse(1, "generic_usable_menu")?;
        let minimized_menu = parse(1, "minimized_menu")?;
        let guild_furni_menu = parse(1, "guild_furni_menu")?;
        let wired_context_menu = parse(1, "wired_context_menu")?;
        let use_product_frame = parse(1, "use_product_widget_frame_plant_seed_xml")?;
        let clothing_confirmation = parse(1, "use_product_controller_purchasable_clothing_xml")?;
        let furniture_label = parse(1, "furniture_label_xml")?;
        let furniture_label_settings = parse(1, "furniture_label_settings_xml")?;
        let area_hide = parse(1, "area_hide_ui_xml")?;
        let doorbell = DoorbellLayouts {
            visitor: parse(4, "doorbell_xml")?,
            alert: parse(4, "nav_simple_alert_xml")?,
            owner: parse(1, "doorbell")?,
            entry: parse(1, "doorbell_list_entry")?,
        };
        let stickie = parse(1, "stickie")?;
        let room_tools = RoomToolsLayouts {
            toolbar: parse(1, "room_tools_toolbar_xml")?,
            history: parse(1, "room_tools_history_xml")?,
            history_item: parse(1, "room_tools_history_item_xml")?,
            share: parse(1, "share_room_xml")?,
        };
        let user_view = parse(1, "user_view")?;
        let me_menu = parse(2, "me_menu_new_view_xml")?;
        let prog_menu = parse(2, "prog_menu_view_xml")?;
        let (bottom_border, bottom_bar, purse) =
            (parse(2, "bottom_background_border_xml")?, parse(2, "bottom_bar_left_xml")?, parse(2, "purse_xml")?);
        let purse_seasonal = parse(2, "purse_indicator_seasonal_xml")?;
        let (friend_bar, friend_tab, find_tab) =
            (parse(3, "new_bar_xml")?, parse(3, "new_friend_entity_xml")?, parse(3, "add_friends_tab_xml")?);
        let (friend_controls, friend_facebook) = (parse(3, "new_controls_piece_xml")?, parse(3, "facebook_piece_xml")?);
        let hotel_view = parse(3, "landing_view_default_dynamic_layout_xml")?;
        let landing = crate::content::layouts::LandingLayouts::load(|name| parse(3, name), |name| parse(0, name))?;
        let event_info = parse(4, "iro_event_info_xml")?;
        let navigator = parse(5, "navigator_frame_2_xml")?;
        let (inventory, inventory_thumb) = (parse(6, "inventory_xml")?, parse(6, "inventory_thumb_xml")?);
        let inventory_trading =
            [parse(6, "inventory_trading_xml")?, parse(6, "inventory_trading_minimized_xml")?, parse(6, "inventory_trading_wired_xml")?];
        let selling = crate::content::layouts::SellingLayouts::load(|name| parse(6, name))?;
        let (room_info, room_tag, room_property) =
            (parse(5, "room_info_popup_bubble_xml")?, parse(5, "tag_xml")?, parse(5, "property_xml")?);
        let catalog = CatalogLayouts {
            window: parse(7, "catalog_ubuntu_with_tabs")?,
            builder_window: parse(7, "catalog_ubuntu")?,
            builder_widget: parse(7, "builderWidget")?,
            page: parse(7, "layout_default_3x3")?,
            front_page: parse(7, "layout_frontpage_featured")?,
            product_view: parse(7, "productViewWidget")?,
            item_grid: parse(7, "itemGridWidget")?,
            purchase: parse(7, "purchaseWidget")?,
            price_badge: parse(7, "priceDisplayWidget")?,
            price: parse(7, "price_display")?,
            grid_item: parse(7, "gridItem")?,
            grid_item_single: parse(7, "grid_item_with_price_single")?,
            grid_item_multi: parse(7, "grid_item_with_price_multi")?,
            confirmation: parse(7, "purchase_confirmation")?,
            gift_wrapping: parse(7, "gift_wrapping")?,
            gift_palette_item: parse(7, "gift_palette_item")?,
            gift_suggestion: parse(7, "suggestion_list_item_new")?,
            colour_grid: parse(7, "colourGridWidget")?,
            colour_cell: parse(7, "color_chooser_cell")?,
            earnings: parse(7, "vault_view_xml")?,
            pages: CATALOG_PAGE_LAYOUTS
                .iter()
                .filter_map(|&code| {
                    parse(7, &format!("layout_{code}")).map_err(|e| log::warn!("catalog layout {code}: {e}")).ok().map(|l| (code, l))
                })
                .collect(),
            market: crate::content::layouts::MarketplaceLayouts::load(|name| parse(7, name))?,
            club: crate::content::club::ClubPageLayouts::load(|name| parse(7, name))?,
        };
        let quests = QuestLayouts {
            list: parse(8, "Quests")?,
            entry: parse(8, "QuestEntry")?,
            campaign: parse(8, "Campaign")?,
            quest: parse(8, "Quest")?,
            arrows: parse(8, "EntryArrows")?,
            campaign_completed: parse(8, "CampaignCompleted")?,
            details: parse(8, "QuestDetails")?,
            tracker: parse(8, "QuestTracker")?,
            progress_bar: parse(8, "ProgressBar")?,
            completed: parse(8, "QuestCompletedDialog")?,
            next_timer: parse(8, "NextQuestTimer")?,
        };
        let groups_bundle = bundles.iter().position(|b| b.url("group_info_window").is_some()).unwrap_or_default();
        let groups = GroupLayouts {
            info_window: parse(groups_bundle, "group_info_window")?,
            info: parse(groups_bundle, "group")?,
            room_info: parse(groups_bundle, "group_room_info")?,
            members_window: parse(groups_bundle, "guild_members_window")?,
            member_entry: parse(groups_bundle, "member_entry")?,
            club_required: parse(groups_bundle, "club_required")?,
            profile: parse(groups_bundle, "new_extended_profile")?,
            profile_badge_details: parse(groups_bundle, "extended_profile_badge_details")?,
            group_entry: parse(groups_bundle, "group_entry")?,
            no_groups: parse(groups_bundle, "no_groups")?,
        };
        let group_manage = crate::content::layouts::GroupManageLayouts::load(|name| parse(groups_bundle, name))?;
        let (alert, confirm) = (parse(0, "habbo_window_alert_xml")?, parse(0, "habbo_window_confirm_xml")?);
        let simple_alert = parse(0, "simple_alert_xml")?;
        let unseen_counter = parse(0, "unseen_item_counter_xml")?;
        let (style_menu, style_cell, font_cell) = (
            parse(1, "styleselector_menu_new_xml")?,
            parse(1, "chatinput_chatstyle_template_xml")?,
            parse(1, "chatinput_chatfontsize_template_xml")?,
        );
        let achievements = AchievementLayouts {
            window: parse(8, "Achievements")?,
            category: parse(8, "AchievementCategory")?,
            achievement: parse(8, "Achievement")?,
            progress_bar: parse(8, "ProgressBar")?,
        };
        let wired_styles = WiredStyleLayouts {
            volter: parse(10, "wired_style_volter_xml")?,
            illumina: parse(10, "wired_style_illumina_xml")?,
            volter_yellow: parse(10, "wired_style_volter_yellow_xml")?,
            volter_blue: parse(10, "wired_style_volter_blue_xml")?,
            volter_green: parse(10, "wired_style_volter_green_xml")?,
            ubuntu: parse(10, "wired_style_ubuntu_xml")?,
        };
        let wired_value_icons = parse(10, "value_or_variable_input_icons_xml")?;
        let wired_scroll_list = parse(10, "vertical_scroll_list_view_xml")?;
        let hierarchical_dropdown = parse(0, "hierarchical_dropdown_xml")?;
        let wired_ui = WiredUiLayouts {
            dialog: parse(10, "wired_ui_dialog_xml")?,
            keyboard: parse(10, "wired_ui_keyboard_xml")?,
            cutscene: parse(10, "wired_ui_cutscene_xml")?,
            safety_warning: parse(10, "wired_ui_safety_warning_xml")?,
        };
        let wired_menu = crate::content::layouts::WiredMenuLayouts::load(|name| parse(10, name))?;
        let table = parse(0, "table_view_xml")?;
        let chooser = crate::content::layouts::ChooserLayouts {
            users: parse(1, "new_user_chooser_view")?,
            furni: parse(1, "new_furni_chooser_view")?,
        };
        let wired_link = crate::content::layouts::WiredLinkLayouts::load(|name| parse(10, name))?;
        let cinematic = crate::content::layouts::CinematicLayouts {
            camera: parse(1, "cinematic_camera_xml")?,
            speech: parse(1, "cinematic_speech_xml")?,
        };
        let chests = crate::content::layouts::ChestLayouts::load(|name| parse(10, name), |name| parse(0, name))?;
        let friend_list = FriendListLayouts {
            window: parse(11, "main_window_xml")?,
            tab_content: parse(11, "tab_content_xml")?,
            friend_entry: parse(11, "friend_entry_xml")?,
            friends_footer: parse(11, "friends_footer_xml")?,
            requests_footer: parse(11, "friend_requests_footer_xml")?,
            search_footer: parse(11, "search_footer_xml")?,
            request_entry: parse(11, "friend_request_entry_xml")?,
            search_entry: parse(11, "search_entry_xml")?,
            invite_confirm: parse(11, "room_invite_confirm_xml")?,
            pagelink: parse(11, "pagelink_xml")?,
            relationship_chooser: parse(11, "relationship_chooser_xml")?,
        };
        let messenger = MessengerLayouts {
            window: parse(12, "messenger_xml")?,
            chat_bubble: parse(0, "illumina_chat_bubble_xml")?,
            input: parse(0, "illumina_input_xml")?,
            timestamp: parse(0, "updating_timestamp_xml")?,
        };
        let room_settings = crate::content::layouts::RoomSettingsLayouts::load(|name| parse(4, name))?;
        let create_room = crate::content::layouts::CreateRoomLayouts::load(|name| parse(4, name))?;
        let offers = crate::content::layouts::OfferLayouts::load(|name| parse(7, name))?;
        let notices = bundles.iter().position(|b| b.url("layout_notification_xml").is_some()).unwrap_or_default();
        let help = bundles.iter().position(|b| b.url("topics_flow_help_xml").is_some()).unwrap_or_default();
        let config = bundles[notices].text(http, "habbo_notifications_config_xml").await?;
        let notifications = NotificationLayouts::load(&|name| parse(notices, name), config)?;
        let help = HelpLayouts::load(&|name| parse(help, name))?;
        let editor = bundles.iter().position(|b| b.url("AvatarEditorContent").is_some()).unwrap_or_default();
        let avatar_editor = crate::content::layouts::AvatarEditorLayouts::load(|name| parse(editor, name))?;
        let habbicons = crate::content::layouts::HabbiconLayouts::load(|name| parse(1, name), |name| parse(12, name), |name| parse(7, name))?;
        let page_style = bundles[0].text(http, PagesLayouts::STYLE_SHEET).await?;
        let pages = PagesLayouts::load(|name| parse(0, name), &page_style)?;
        let floor_plan = crate::content::layouts::FloorPlanLayouts::load(|name| parse(0, name))?;
        let leaderboard = bundles.iter().position(|b| b.url("badge_leaderboard_view").is_some()).unwrap_or(groups_bundle);
        let badge_leaderboard = parse(leaderboard, "badge_leaderboard_view")?;
        let welcome = bundles.iter().position(|b| b.url("welcome_name_change_xml").is_some()).unwrap_or_default();
        let name_change = crate::content::layouts::NameChangeLayouts::load(|name| parse(editor, name), |name| parse(welcome, name))?;
        let pets = crate::content::pets::PetLayouts::load(|name| parse(1, name), |name| parse(0, name), |name| parse(6, name))?;
        let effects = crate::content::layouts::EffectsLayouts::load(|name| parse(1, name))?;
        let club = crate::content::club::ClubLayouts::load(&crate::content::club::Sources {
            catalog: &|name| parse(7, name),
            toolbar: &|name| parse(2, name),
            notifications: &|name| parse(notices, name),
            room_ui: &|name| parse(1, name),
        })?;
        let camera = crate::content::layouts::CameraLayouts::load(|name| parse(1, name))?;
        let product_icon = parse(0, "product_icon_xml")?;
        let daily_tasks = crate::content::layouts::DailyTaskLayouts::load(|name| parse(8, name))?;
        let reward_track = crate::content::layouts::RewardTrackLayouts::load(|name| parse(8, name))?;
        let forums = crate::content::layouts::ForumLayouts::load(|name| parse(3, name))?;
        let gifts = crate::content::layouts::GiftLayouts::load(|name| parse(1, name))?;
        let mystery_box = crate::content::layouts::MysteryBoxLayouts::load(|name| parse(1, name))?;
        let furni_dialogs = crate::content::furni_dialogs::FurniDialogLayouts::load(|name| parse(1, name))?;
        let crackable_view = parse(1, "crackable_furni_view")?;
        laps.lap("layouts");
        bundles.push(Bundle::load(http, root, crate::content::pets::OBJECT_LIBRARY).await?);
        let sprites = bundles.iter_mut().rev().flat_map(|bundle| std::mem::take(&mut bundle.sprites)).collect();
        let image_library = variables.get(IMAGE_LIBRARY).unwrap_or_default();
        let questing_library = variables.get(QUESTING_LIBRARY).unwrap_or_default();
        Ok(Self {
            theme,
            templates,
            skins,
            bundles,
            games: std::sync::OnceLock::new(),
            sprites,
            image_library,
            questing_library,
            event_info,
            navigator,
            inventory,
            inventory_thumb,
            inventory_trading,
            room_info,
            room_tag,
            room_property,
            chat_input,
            own_avatar_menu,
            avatar_menu,
            avatar_info,
            usable_menu,
            minimized_menu,
            guild_furni_menu,
            wired_context_menu,
            use_product_frame,
            clothing_confirmation,
            furni_view,
            furniture_label,
            furniture_label_settings,
            area_hide,
            doorbell,
            stickie,
            user_view,
            bottom_border,
            bottom_bar,
            me_menu,
            prog_menu,
            friend_bar,
            friend_tab,
            find_tab,
            friend_controls,
            friend_facebook,
            hotel_view,
            landing,
            purse,
            purse_seasonal,
            unseen_counter,
            room_tools,
            catalog,
            selling,
            quests,
            groups,
            alert,
            confirm,
            simple_alert,
            style_menu,
            style_cell,
            font_cell,
            achievements,
            wired_styles,
            wired_ui,
            wired_value_icons,
            wired_scroll_list,
            hierarchical_dropdown,
            wired_menu,
            table,
            chooser,
            wired_link,
            cinematic,
            chests,
            friend_list,
            messenger,
            room_settings,
            create_room,
            offers,
            notifications,
            help,
            avatar_editor,
            habbicons,
            pages,
            floor_plan,
            badge_leaderboard,
            name_change,
            pets,
            group_manage,
            effects,
            club,
            camera,
            product_icon,
            daily_tasks,
            reward_track,
            forums,
            gifts,
            mystery_box,
            furni_dialogs,
            crackable_view,
        })
    }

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

pub struct Include {
    pub name: &'static str,
    pub json: bytes::Bytes,
    pub png: bytes::Bytes,
}

const ARCHIVE_ROOT: &str = "/generated";
const INCLUDE_ROOT: &str = "/local_include";
const LOCAL_INCLUDE_ROOT: &str = "/include";

async fn include_bundle(http: &Http, root: &str, name: &str) -> Result<Bundle, String> {
    let root = root.trim_end_matches('/');
    match root.strip_suffix(ARCHIVE_ROOT) {
        Some(release) if root.starts_with("http") => Bundle::archive(http, &format!("{release}{INCLUDE_ROOT}/{name}.hab")).await,
        _ => Bundle::load(http, &format!("{}{LOCAL_INCLUDE_ROOT}", root.trim_end_matches("/assets")), name).await,
    }
}

async fn bundle_bytes(http: &Http, bundle: &Bundle, entry: &str) -> Result<bytes::Bytes, String> {
    let url = bundle.url(entry).ok_or(format!("{entry} missing"))?;
    http.get(&url).await.map_err(|e| e.to_string())
}

impl Include {
    pub async fn load(http: &Http, root: &str, name: &'static str) -> Result<Self, String> {
        let bundle = include_bundle(http, root, name).await?;
        Ok(Self {
            name,
            json: bundle_bytes(http, &bundle, &format!("{name}.json")).await?,
            png: bundle_bytes(http, &bundle, &format!("{name}.png")).await?,
        })
    }

    pub async fn json(http: &Http, root: &str, name: &str) -> Result<String, String> {
        let bundle = include_bundle(http, root, name).await?;
        String::from_utf8(bundle_bytes(http, &bundle, &format!("{name}.json")).await?.to_vec()).map_err(|e| e.to_string())
    }
}

pub struct ClientContent {
    pub room: Bundle,
    pub materials: RoomMaterials,
    pub room_assets: RoomAssets,
    pub avatar: AvatarContent,
    pub chat: ChatSkins,
    pub ui: UiContent,
    pub includes: Vec<Include>,
    pub sound: Bundle,
    pub products: Products,
}

const INCLUDES: [&str; 2] = ["TileCursor", "SelectionArrow"];

impl ClientContent {
    pub async fn load(http: &Http, root: &str, gamedata: &Gamedata, views: &Library) -> Result<Self, String> {
        let interface = async || {
            let source = ViewLayouts { library: views, shared: crate::views::components(), texts: &gamedata.texts };
            UiContent::load(http, root, &gamedata.variables, &source).await
        };
        let (ui, game) = task::both(interface, async || GameContent::load(http, root, gamedata).await).await;
        let GameContent { room, materials, room_assets, avatar, chat, includes, sound, products } = game?;
        Ok(Self { room, materials, room_assets, avatar, chat, ui: ui?, includes, sound, products })
    }
}

struct GameContent {
    room: Bundle,
    materials: RoomMaterials,
    room_assets: RoomAssets,
    avatar: AvatarContent,
    chat: ChatSkins,
    includes: Vec<Include>,
    sound: Bundle,
    products: Products,
}

impl GameContent {
    async fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let mut laps = Laps::start();
        let room = Bundle::load(http, root, "room-content").await?;
        let materials = RoomMaterials::parse(&room.text(http, "room_visualization").await?).map_err(|e| e.to_string())?;
        let room_assets = RoomAssets::parse(&room.text(http, "room_assets").await?).map_err(|e| e.to_string())?;
        laps.lap("room content");
        let avatar = AvatarContent::load(http, root, gamedata).await?;
        laps.lap("avatar content");
        let chat = ChatSkins::load(http, root).await?;
        let mut includes = Vec::with_capacity(INCLUDES.len());
        for name in INCLUDES {
            match Include::load(http, root, name).await {
                Ok(include) => includes.push(include),
                Err(e) => log::warn!("{name}: {e}"),
            }
        }
        let sound = Bundle::load(http, root, crate::modules::game_sound::generic::BUNDLE).await?;
        let products = load_products(http, gamedata).await;
        laps.lap("chat skins, sounds and products");
        Ok(Self { room, materials, room_assets, avatar, chat, includes, sound, products })
    }
}

const SNOW_SUITS: &str = include_str!("snow_suits.xml");
const PRODUCT_DATA: &str = "productdata";

async fn load_products(http: &Http, gamedata: &Gamedata) -> Products {
    let Some(url) = gamedata.resources.get(PRODUCT_DATA) else { return Products::default() };
    let parsed = http.get(url).await.map_err(|e| e.to_string()).and_then(|json| Products::parse(&json).map_err(|e| e.to_string()));
    parsed.unwrap_or_else(|e| {
        log::warn!("product data: {e}");
        Products::default()
    })
}

pub async fn load_fonts(http: &Http, root: &str) -> Result<Vec<(FontFace, text::Font)>, String> {
    let bundle = Bundle::load(http, root, "window-manager-com").await?;
    let loaded = task::gather(&FontFace::ALL, LOADERS, async |&face| (face, load_font(http, &bundle, face).await)).await;
    let mut fonts = Vec::with_capacity(loaded.len());
    for (face, font) in loaded {
        match font {
            Ok(font) => fonts.push((face, font)),
            Err(e) => log::warn!("font {}: {e}", face.asset()),
        }
    }
    Ok(fonts)
}

pub async fn load_deferred_font(http: &Http, root: &str, face: FontFace) -> Result<text::Font, String> {
    load_font(http, &Bundle::load(http, root, "window-manager-com").await?, face).await
}

async fn load_font(http: &Http, bundle: &Bundle, face: FontFace) -> Result<text::Font, String> {
    let bytes = bundle_bytes(http, bundle, face.asset()).await?;
    text::Font::parse(&bytes).map_err(|e| e.to_string())
}
