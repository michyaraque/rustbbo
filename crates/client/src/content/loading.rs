use assets::fetch::Http;
use assets::gamedata::Variables;
use platform::task;
use ui::paint::Theme;
use ui::text::TextStyles;

use super::bundle::Bundle;
use super::feature_layouts::{
    AchievementLayouts, CATALOG_PAGE_LAYOUTS, CatalogLayouts, DoorbellLayouts, FriendListLayouts, GroupLayouts, MessengerLayouts,
    QuestLayouts, RoomToolsLayouts, WiredStyleLayouts, WiredUiLayouts,
};
use super::help::{HELP_BUNDLE, HelpLayouts, NOTIFICATIONS_BUNDLE, NotificationLayouts};
use super::interface::{LayoutSource, Skinning, UiContent};
use super::laps::Laps;
use super::layouts::PagesLayouts;
use super::{GROUPS_BUNDLE, LOADERS};

const IMAGE_LIBRARY: &str = "image.library.url";
const QUESTING_LIBRARY: &str = "image.library.questing.url";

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
            product_extra: parse(7, "badgeDisplayWidget")?,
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
        let habbicons =
            crate::content::layouts::HabbiconLayouts::load(|name| parse(1, name), |name| parse(12, name), |name| parse(7, name))?;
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
}
