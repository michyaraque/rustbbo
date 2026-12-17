use ahash::AHashMap;
use assets::fetch::Http;
use assets::gamedata::Gamedata;
use avatar::actions::Actions;
use avatar::animation::Animations;
use avatar::compose::Inputs;
use avatar::effects::EffectAnimation;
use avatar::figure::{FigureData, FigureMap};
use room::materials::RoomMaterials;
use ui::expand::{Templates, expand};
use ui::layout::Layout;
use ui::paint::Theme;
use ui::skin::Descriptions;
use ui::text::TextStyles;

use crate::engine::text::FontFace;
use crate::help_content::{HELP_BUNDLE, HelpLayouts, NOTIFICATIONS_BUNDLE, NotificationLayouts};
use serde::Deserialize;

pub const DEFAULT_CLIENT_ASSETS: &str = "https://images.habbo.com/habbo-clients/classic-js/prod/140_classic-js-017c98ab5911/generated";

#[derive(Deserialize)]
struct BundleEntry {
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct BundleIndex {
    entries: Vec<BundleEntry>,
}

pub struct Bundle {
    base: String,
    files: AHashMap<Box<str>, Box<str>>,
}

impl Bundle {
    pub fn load(http: &Http, root: &str, folder: &str) -> Result<Self, String> {
        let base = format!("{}/{folder}", root.trim_end_matches('/'));
        let index: BundleIndex =
            serde_json::from_str(&http.get_text(&format!("{base}/bundle.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let files = index.entries.into_iter().map(|e| (e.name.into_boxed_str(), e.file.into_boxed_str())).collect();
        Ok(Self { base, files })
    }

    pub fn url(&self, name: &str) -> Option<String> {
        self.files.get(name).map(|f| format!("{}/{f}", self.base))
    }

    pub fn text(&self, http: &Http, name: &str) -> Result<String, String> {
        let url = self.url(name).ok_or_else(|| format!("{name} missing from bundle"))?;
        http.get_text(&url).map_err(|e| e.to_string())
    }
}

pub struct AvatarContent {
    pub figure: FigureData,
    pub map: FigureMap,
    pub animations: Animations,
    pub actions: Actions,
    pub dances: Vec<EffectAnimation>,
}

impl AvatarContent {
    pub fn inputs(&self) -> Inputs<'_> {
        Inputs { data: &self.figure, map: &self.map, animations: &self.animations, actions: &self.actions, dances: &self.dances }
    }
}

impl AvatarContent {
    pub fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let figure_url = gamedata.figure_data_url().ok_or("gamedata has no figurepartlist_json")?;
        let figure = FigureData::parse_json(&http.get_text(figure_url).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let map_url = gamedata.figure_map_url().ok_or("no figure map url")?;
        let map = FigureMap::parse(&http.get_text(&map_url).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let lib = Bundle::load(http, root, "avatar-render-lib")?;
        let animations = Animations::parse(&lib.text(http, "HabboAvatarAnimation")?).map_err(|e| e.to_string())?;
        let actions_url = gamedata.avatar_actions_url().ok_or("no avatar actions url")?;
        let actions_xml = http.get_text(&actions_url).map_err(|e| e.to_string())?;
        let actions = Actions::parse(&actions_xml, &lib.text(http, "HabboAvatarPartSets")?).map_err(|e| e.to_string())?;
        let dances = (1..=4)
            .map(|n| Include::json(http, root, &format!("Dance{n}")).and_then(|j| EffectAnimation::parse(&j).map_err(|e| e.to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        log::info!(
            "avatar data: {} sets, {} figure libraries, {} actions, {} dances",
            figure.set_count(),
            map.len(),
            actions.len(),
            dances.len()
        );
        Ok(Self { figure, map, animations, actions, dances })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BubbleSkin {
    pub slice: [u16; 4],
    pub pointer_y: i32,
    pub face: Option<[i32; 2]>,
    pub margins: [i32; 4],
    pub overlap: [i32; 4],
    pub text_color: u32,
    pub font_size: u16,
    pub anonymous: bool,
}

impl BubbleSkin {
    pub fn parse(text: &str) -> Self {
        let mut skin = Self { font_size: 12, ..Self::default() };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            if key.trim() == "anonymous" {
                skin.anonymous = value.trim() == "true";
                continue;
            }
            let nums: Vec<i64> = value
                .split(',')
                .filter_map(|v| {
                    let v = v.trim();
                    v.strip_prefix("0x").map_or_else(|| v.parse().ok(), |h| i64::from_str_radix(h, 16).ok())
                })
                .collect();
            let n = |i: usize| nums.get(i).copied().unwrap_or(0);
            match key.trim() {
                "9sliceXY" => (skin.slice[0], skin.slice[1]) = (n(0) as u16, n(1) as u16),
                "9sliceWH" => (skin.slice[2], skin.slice[3]) = (n(0) as u16, n(1) as u16),
                "pointerY" => skin.pointer_y = n(0) as i32,
                "faceXY" => skin.face = Some([n(0) as i32, n(1) as i32]),
                "textFieldMargins" => skin.margins = [n(0) as i32, n(1) as i32, n(2) as i32, n(3) as i32],
                "overlapRect" => skin.overlap = [n(0) as i32, n(1) as i32, n(2) as i32, n(3) as i32],
                "textColorRGB" => skin.text_color = n(0) as u32,
                "fontSize" => skin.font_size = n(0).max(1) as u16,
                _ => {}
            }
        }
        skin
    }
}

struct ChatStyle {
    asset: Box<str>,
    notification: bool,
    flags: StyleFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StyleFlags {
    pub system: bool,
    pub purchasable: bool,
    pub hc_only: bool,
    pub staff_overrideable: bool,
    pub ambassador_only: bool,
}

pub struct ChatSkins {
    pub bundle: Bundle,
    styles: AHashMap<i32, ChatStyle>,
    order: Vec<i32>,
    skins: AHashMap<Box<str>, BubbleSkin>,
}

const DEFAULT_BUBBLE: &str = "normal";
const SKIN_LOADERS: usize = 8;

impl ChatSkins {
    pub fn load(http: &Http, root: &str) -> Result<Self, String> {
        let bundle = Bundle::load(http, root, "free-flow-chat-com")?;
        let xml = bundle.text(http, "chatstyles_xml")?;
        let mut styles = AHashMap::new();
        let mut order = Vec::new();
        for tag in xml.split("<style ").skip(1) {
            let attr = |name: &str| {
                tag.split(&format!(" {name}=\""))
                    .nth(1)
                    .or_else(|| tag.strip_prefix(&format!("{name}=\"")))
                    .and_then(|v| v.split('"').next())
            };
            if let (Some(id), Some(asset)) = (attr("id").and_then(|i| i.parse().ok()), attr("assetId")) {
                let flag = |name: &str| attr(name) == Some("true");
                let flags = StyleFlags {
                    system: flag("systemStyle"),
                    purchasable: flag("purchasable"),
                    hc_only: flag("hcOnly"),
                    staff_overrideable: flag("staffOverrideable"),
                    ambassador_only: flag("ambassadorOnly"),
                };
                order.push(id);
                styles.insert(id, ChatStyle { asset: asset.into(), notification: flag("notification"), flags });
            }
        }
        let mut assets: Vec<&str> = styles.values().map(|s| &*s.asset).collect();
        assets.push(DEFAULT_BUBBLE);
        assets.sort_unstable();
        assets.dedup();
        let per_thread = assets.len().div_ceil(SKIN_LOADERS).max(1);
        let skins: AHashMap<Box<str>, BubbleSkin> = std::thread::scope(|scope| {
            let workers: Vec<_> = assets
                .chunks(per_thread)
                .map(|chunk| {
                    let bundle = &bundle;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .filter_map(|&asset| {
                                let text = bundle.text(http, &format!("style_{asset}_regpoints")).ok()?;
                                Some((Box::<str>::from(asset), BubbleSkin::parse(&text)))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        });
        order.retain(|id| styles.get(id).is_some_and(|s| skins.contains_key(&s.asset)));
        Ok(Self { bundle, styles, order, skins })
    }

    pub fn style(&self, id: i32) -> (&str, BubbleSkin) {
        let asset = self.styles.get(&id).map(|s| &*s.asset).filter(|a| self.skins.contains_key(*a)).unwrap_or(DEFAULT_BUBBLE);
        (asset, self.skins.get(asset).copied().unwrap_or_default())
    }

    pub fn styles(&self) -> impl Iterator<Item = (i32, StyleFlags)> + '_ {
        self.order.iter().filter_map(|id| self.styles.get(id).map(|s| (*id, s.flags)))
    }

    pub fn selector_preview(&self, id: i32) -> Option<String> {
        self.styles.get(&id).map(|s| format!("style_{}_selector_preview", s.asset))
    }

    pub fn is_notification(&self, id: i32) -> bool {
        self.styles.get(&id).is_some_and(|s| s.notification)
    }
}

fn load_templates(http: &Http, bundle: &Bundle, descriptions: &Descriptions) -> Templates {
    let mut templates = Templates::default();
    let mut names: Vec<&str> = descriptions.window_layouts().filter(|n| bundle.url(n).is_some()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        match bundle.text(http, name) {
            Ok(xml) => {
                if let Err(e) = templates.insert(name, &xml) {
                    log::warn!("window layout {name}: {e}");
                }
            }
            Err(e) => log::warn!("window layout {name}: {e}"),
        }
    }
    templates
}

const IMAGE_LIBRARY: &str = "image.library.url";
const IMAGE_LIBRARY_REF: &str = "${image.library.url}";
const QUESTING_LIBRARY: &str = "image.library.questing.url";
const QUESTING_LIBRARY_REF: &str = "${image.library.questing.url}";

pub struct AchievementLayouts {
    pub window: Layout,
    pub category: Layout,
    pub achievement: Layout,
    pub progress_bar: Layout,
}

pub struct CatalogLayouts {
    pub window: Layout,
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
    pub colour_grid: Layout,
    pub colour_cell: Layout,
    pub pages: Vec<(&'static str, Layout)>,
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
}

pub const CATALOG_PAGE_LAYOUTS: [&str; 10] = [
    "info_duckets",
    "info_loyalty",
    "info_rentables",
    "pets2",
    "pets3",
    "monkey",
    "recycler_info",
    "guild_frontpage",
    "single_bundle",
    "trophies",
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
    pub remove_confirm: Layout,
    pub invite_confirm: Layout,
    pub pagelink: Layout,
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
    bundles: Vec<Bundle>,
    image_library: String,
    questing_library: String,
    pub chat_input: Layout,
    pub own_avatar_menu: Layout,
    pub avatar_menu: Layout,
    pub furni_view: Layout,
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
    pub friend_facebook: Layout,
    pub purse: Layout,
    pub room_tools: RoomToolsLayouts,
    pub event_info: Layout,
    pub navigator: Layout,
    pub inventory: Layout,
    pub inventory_thumb: Layout,
    pub inventory_trading: [Layout; 2],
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
    pub wired_style: Layout,
    pub friend_list: FriendListLayouts,
    pub messenger: MessengerLayouts,
    pub settings: crate::layouts::SettingsLayouts,
    pub room_settings: crate::layouts::RoomSettingsLayouts,
    pub notifications: NotificationLayouts,
    pub help: HelpLayouts,
}

impl UiContent {
    pub fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let bundles = vec![
            Bundle::load(http, root, "window-manager-com")?,
            Bundle::load(http, root, "room-ui-com")?,
            Bundle::load(http, root, "toolbar-com")?,
            Bundle::load(http, root, "friend-bar-com")?,
            Bundle::load(http, root, "navigator-com")?,
            Bundle::load(http, root, "new-navigator")?,
            Bundle::load(http, root, "inventory-com")?,
            Bundle::load(http, root, "catalog-com")?,
            Bundle::load(http, root, "quest-engine-com")?,
            Bundle::load(http, root, "groups-com")?,
            Bundle::load(http, root, "user-defined-room-events-com")?,
            Bundle::load(http, root, "friend-list-com")?,
            Bundle::load(http, root, "messenger-com")?,
            Bundle::load(http, root, NOTIFICATIONS_BUNDLE)?,
            Bundle::load(http, root, HELP_BUNDLE)?,
        ];
        let descriptions = Descriptions::parse(&bundles[0].text(http, "habbo_element_description_xml")?).map_err(|e| e.to_string())?;
        let theme = Theme { descriptions, text: TextStyles::parse(&bundles[0].text(http, "text_styles_css")?) };
        let templates = load_templates(http, &bundles[0], &theme.descriptions);
        let texts = |key: &str| gamedata.texts.get(key);
        let parse = |bundle: usize, name: &str| -> Result<Layout, String> {
            let mut layout = Layout::parse(&bundles[bundle].text(http, name)?, texts).map_err(|e| e.to_string())?;
            expand(&mut layout.root, &theme.descriptions, &templates);
            Ok(layout)
        };
        let (chat_input, own_avatar_menu, furni_view) =
            (parse(1, "chatinput_window_new")?, parse(1, "own_avatar_menu")?, parse(1, "furni_view")?);
        let avatar_menu = parse(1, "avatar_menu_widget")?;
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
        let (friend_bar, friend_tab, find_tab) =
            (parse(3, "new_bar_xml")?, parse(3, "new_friend_entity_xml")?, parse(3, "add_friends_tab_xml")?);
        let (friend_controls, friend_facebook) = (parse(3, "new_controls_piece_xml")?, parse(3, "facebook_piece_xml")?);
        let hotel_view = parse(3, "landing_view_default_dynamic_layout_xml")?;
        let event_info = parse(4, "iro_event_info_xml")?;
        let navigator = parse(5, "navigator_frame_2_xml")?;
        let (inventory, inventory_thumb) = (parse(6, "inventory_xml")?, parse(6, "inventory_thumb_xml")?);
        let inventory_trading = [parse(6, "inventory_trading_xml")?, parse(6, "inventory_trading_minimized_xml")?];
        let (room_info, room_tag, room_property) =
            (parse(5, "room_info_popup_bubble_xml")?, parse(5, "tag_xml")?, parse(5, "property_xml")?);
        let catalog = CatalogLayouts {
            window: parse(7, "catalog_ubuntu_with_tabs")?,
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
            colour_grid: parse(7, "colourGridWidget")?,
            colour_cell: parse(7, "color_chooser_cell")?,
            pages: CATALOG_PAGE_LAYOUTS
                .iter()
                .filter_map(|&code| {
                    parse(7, &format!("layout_{code}")).map_err(|e| log::warn!("catalog layout {code}: {e}")).ok().map(|l| (code, l))
                })
                .collect(),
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
        };
        let (alert, confirm) = (parse(0, "habbo_window_alert_xml")?, parse(0, "habbo_window_confirm_xml")?);
        let simple_alert = parse(0, "simple_alert_xml")?;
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
        let wired_style = parse(10, "wired_style_illumina_xml")?;
        let friend_list = FriendListLayouts {
            window: parse(11, "main_window_xml")?,
            tab_content: parse(11, "tab_content_xml")?,
            friend_entry: parse(11, "friend_entry_xml")?,
            friends_footer: parse(11, "friends_footer_xml")?,
            requests_footer: parse(11, "friend_requests_footer_xml")?,
            search_footer: parse(11, "search_footer_xml")?,
            request_entry: parse(11, "friend_request_entry_xml")?,
            search_entry: parse(11, "search_entry_xml")?,
            remove_confirm: parse(11, "friend_remove_confirm_xml")?,
            invite_confirm: parse(11, "room_invite_confirm_xml")?,
            pagelink: parse(11, "pagelink_xml")?,
        };
        let messenger = MessengerLayouts {
            window: parse(12, "messenger_xml")?,
            chat_bubble: parse(0, "illumina_chat_bubble_xml")?,
            input: parse(0, "illumina_input_xml")?,
            timestamp: parse(0, "updating_timestamp_xml")?,
        };
        let settings = crate::layouts::SettingsLayouts::load(|name| parse(2, name))?;
        let room_settings = crate::layouts::RoomSettingsLayouts::load(|name| parse(4, name))?;
        let notices = bundles.iter().position(|b| b.url("layout_notification_xml").is_some()).unwrap_or_default();
        let help = bundles.iter().position(|b| b.url("topics_flow_help_xml").is_some()).unwrap_or_default();
        let config = bundles[notices].text(http, "habbo_notifications_config_xml")?;
        let notifications = NotificationLayouts::load(&|name| parse(notices, name), config)?;
        let help = HelpLayouts::load(&|name| parse(help, name))?;
        let image_library = gamedata.variables.get(IMAGE_LIBRARY).unwrap_or_default();
        let questing_library = gamedata.variables.get(QUESTING_LIBRARY).unwrap_or_default();
        Ok(Self {
            theme,
            templates,
            bundles,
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
            furni_view,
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
            purse,
            room_tools,
            catalog,
            quests,
            groups,
            alert,
            confirm,
            simple_alert,
            style_menu,
            style_cell,
            font_cell,
            achievements,
            wired_style,
            friend_list,
            messenger,
            settings,
            room_settings,
            notifications,
            help,
        })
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
            None => self.bundles.iter().find_map(|b| b.url(name)),
        }
    }
}

pub struct Include {
    pub name: &'static str,
    pub json: bytes::Bytes,
    pub png: bytes::Bytes,
}

fn include_bundle(http: &Http, root: &str, name: &str) -> Result<Bundle, String> {
    let base = root.trim_end_matches('/').trim_end_matches("assets").to_string() + "include";
    Bundle::load(http, &base, name)
}

fn bundle_bytes(http: &Http, bundle: &Bundle, entry: &str) -> Result<bytes::Bytes, String> {
    bundle.url(entry).ok_or(format!("{entry} missing")).and_then(|u| http.get(&u).map_err(|e| e.to_string()))
}

impl Include {
    pub fn load(http: &Http, root: &str, name: &'static str) -> Result<Self, String> {
        let bundle = include_bundle(http, root, name)?;
        Ok(Self {
            name,
            json: bundle_bytes(http, &bundle, &format!("{name}.json"))?,
            png: bundle_bytes(http, &bundle, &format!("{name}.png"))?,
        })
    }

    pub fn json(http: &Http, root: &str, name: &str) -> Result<String, String> {
        let bundle = include_bundle(http, root, name)?;
        String::from_utf8(bundle_bytes(http, &bundle, &format!("{name}.json"))?.to_vec()).map_err(|e| e.to_string())
    }
}

pub struct ClientContent {
    pub room: Bundle,
    pub materials: RoomMaterials,
    pub avatar: AvatarContent,
    pub chat: ChatSkins,
    pub ui: UiContent,
    pub includes: Vec<Include>,
}

impl ClientContent {
    pub fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let room = Bundle::load(http, root, "room-content")?;
        let materials = RoomMaterials::parse(&room.text(http, "room_visualization")?).map_err(|e| e.to_string())?;
        let avatar = AvatarContent::load(http, root, gamedata)?;
        let chat = ChatSkins::load(http, root)?;
        let ui = UiContent::load(http, root, gamedata)?;
        let includes = ["TileCursor", "SelectionArrow"]
            .into_iter()
            .filter_map(|n| Include::load(http, root, n).map_err(|e| log::warn!("{n}: {e}")).ok())
            .collect();
        Ok(Self { room, materials, avatar, chat, ui, includes })
    }
}

pub fn load_fonts(http: &Http, root: &str) -> Result<Vec<(FontFace, text::Font)>, String> {
    let bundle = Bundle::load(http, root, "window-manager-com")?;
    Ok(FontFace::ALL
        .iter()
        .filter_map(|&face| {
            let bytes = bundle.url(face.asset()).ok_or("missing".to_string()).and_then(|u| http.get(&u).map_err(|e| e.to_string()));
            let font = bytes.and_then(|b| text::Font::parse(&b).map_err(|e| e.to_string()));
            font.map(|f| (face, f)).map_err(|e| log::warn!("font {}: {e}", face.asset())).ok()
        })
        .collect())
}
