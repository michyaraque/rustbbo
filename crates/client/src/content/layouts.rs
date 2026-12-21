use ui::layout::Layout;

pub struct SettingsLayouts {
    pub menu: Layout,
    pub category: Layout,
    pub sound: Layout,
    pub chat: Layout,
    pub other: Layout,
}

impl SettingsLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("settings_xml")?,
            category: parse("setting_category_xml")?,
            sound: parse("me_menu_sound_settings_xml")?,
            chat: parse("toolbar_chat_settings_xml")?,
            other: parse("me_menu_other_settings_xml")?,
        })
    }
}

pub struct RoomSettingsLayouts {
    pub window: Layout,
    pub flat_controller: Layout,
    pub friend: Layout,
    pub banned_user: Layout,
    pub confirm: Layout,
    pub info: Layout,
    pub tag: Layout,
    pub error: Layout,
}

impl RoomSettingsLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            window: parse("ros_room_settings_xml")?,
            flat_controller: parse("ros_flat_controller_xml")?,
            friend: parse("ros_friend_xml")?,
            banned_user: parse("ros_banned_user_xml")?,
            confirm: parse("ros_confirm_xml")?,
            info: parse("iro_room_details_framed_xml")?,
            tag: parse("iro_tag_xml")?,
            error: parse("nav_error_popup_xml")?,
        })
    }
}

pub struct CreateRoomLayouts {
    pub window: Layout,
    pub thumbnail: Layout,
    pub vip_promo: Layout,
}

impl CreateRoomLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            window: parse("roc_create_room_xml")?,
            thumbnail: parse("roc_room_thumbnail_xml")?,
            vip_promo: parse("roc_vip_promo_xml")?,
        })
    }
}

pub struct SellingLayouts {
    pub make_offer: Layout,
    pub buy_tokens: Layout,
}

impl SellingLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self { make_offer: parse("make_marketplace_offer_xml")?, buy_tokens: parse("buy_marketplace_tokens_xml")? })
    }
}

pub struct MarketplaceLayouts {
    pub search_simple: Layout,
    pub search_advanced: Layout,
    pub offer_row: Layout,
    pub offer_details: Layout,
    pub confirmation: Layout,
    pub private_offers: Layout,
}

impl MarketplaceLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            search_simple: parse("marketplace_search_simple")?,
            search_advanced: parse("marketplace_search_advanced")?,
            offer_row: parse("marketplace_offer_row")?,
            offer_details: parse("marketplace_offer_details")?,
            confirmation: parse("marketplace_purchase_confirmation")?,
            private_offers: parse("private_marketplace_offers")?,
        })
    }
}

pub struct OfferLayouts {
    pub minimized: Layout,
    pub dialog: Layout,
    pub confirmation: Layout,
}

impl OfferLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            minimized: parse("targeted_offer_minimized_xml")?,
            dialog: parse("targeted_offer_dialog_xml")?,
            confirmation: parse("targeted_offer_purchase_confirmation_xml")?,
        })
    }
}

pub struct WiredMenuLayouts {
    pub view: Layout,
    pub error_info: Layout,
    pub table: Layout,
    pub picker: Layout,
    pub logs: Layout,
    pub owners: Layout,
    pub holder: Layout,
    pub bubble: Layout,
    pub transaction_overview: Layout,
    pub transaction_details: Layout,
}

impl WiredMenuLayouts {
    pub fn load(wired: impl Fn(&str) -> Result<Layout, String>, window: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            view: wired("wired_menu_view_xml")?,
            error_info: wired("error_info_view_xml")?,
            table: window("table_view_xml")?,
            picker: wired("search_tree_dropdown_xml")?,
            logs: wired("logs_overview_xml")?,
            owners: wired("variables_management_overview_xml")?,
            holder: wired("variables_management_detail_xml")?,
            bubble: wired("variable_value_info_bubble_xml")?,
            transaction_overview: wired("transaction_overview_xml")?,
            transaction_details: wired("transaction_details_xml")?,
        })
    }
}

pub struct CinematicLayouts {
    pub camera: Layout,
    pub speech: Layout,
}

pub struct ChestLayouts {
    pub window: Layout,
    pub furni: Layout,
    pub coins: Layout,
    pub upgrade: Layout,
    pub wired_upgrade: Layout,
    pub overlay: Layout,
    pub limited_overlay: Layout,
}

impl ChestLayouts {
    pub fn load(wired: impl Fn(&str) -> Result<Layout, String>, window: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            window: wired("chest_generic_xml")?,
            furni: wired("furni_chest_contents_xml")?,
            coins: wired("coins_chest_contents_xml")?,
            upgrade: wired("chest_upgrade_xml")?,
            wired_upgrade: wired("chest_wired_upgrade_xml")?,
            overlay: window("chest_overlay_griditem_xml")?,
            limited_overlay: window("unique_item_overlay_griditem_xml")?,
        })
    }
}

pub const AVATAR_EDITOR_BUNDLE: &str = "avatar-editor-com";

pub struct AvatarEditorLayouts {
    pub frame: Layout,
    pub content: Layout,
    pub outfit: Layout,
    pub wardrobe: Layout,
    pub effect_item: Layout,
}

impl AvatarEditorLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            frame: parse("AvatarEditorFrame")?,
            content: parse("AvatarEditorContent")?,
            outfit: parse("Outfit")?,
            wardrobe: parse("avatareditor_wardrobe_base")?,
            effect_item: parse("avatar_editor_effect_griditem_xml")?,
        })
    }
}

pub struct HabbiconLayouts {
    pub selector: Layout,
    pub picker: Layout,
    pub hub: Layout,
    pub purchase: Layout,
}

impl HabbiconLayouts {
    pub fn load(
        room_ui: impl Fn(&str) -> Result<Layout, String>,
        messenger: impl Fn(&str) -> Result<Layout, String>,
        catalog: impl Fn(&str) -> Result<Layout, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            selector: room_ui("habbiconselector_menu_xml")?,
            picker: messenger("messenger_habbicon_picker_xml")?,
            hub: catalog("habbicon_view_xml")?,
            purchase: catalog("habbicon_purchase_confirmation_xml")?,
        })
    }
}

pub struct LandingLayouts {
    pub grid: Layout,
    pub separator: Layout,
    pub generic: Layout,
    pub container: Layout,
    pub avatar: Layout,
    pub moving_object: Layout,
    pub caption: Layout,
    pub subcaption: Layout,
    pub bodytext: Layout,
    pub title: Layout,
    pub spacing: Layout,
    pub button: Layout,
    pub link: Layout,
    pub timer: Layout,
    pub countdown: Layout,
    pub bonus_rare: Layout,
}

impl LandingLayouts {
    pub fn load(
        parse: impl Fn(&str) -> Result<Layout, String>,
        windows: impl Fn(&str) -> Result<Layout, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            grid: parse("dynamic_widget_grid_xml")?,
            separator: parse("dynamic_widget_grid_separator_xml")?,
            generic: parse("generic_widget_xml")?,
            container: parse("widget_container_widget_xml")?,
            avatar: parse("avatar_image_xml")?,
            moving_object: parse("moving_object_floating_xml")?,
            caption: parse("element_caption_xml")?,
            subcaption: parse("element_subcaption_xml")?,
            bodytext: parse("element_bodytext_xml")?,
            title: parse("element_title_xml")?,
            spacing: parse("element_spacing_xml")?,
            button: parse("element_button_xml")?,
            link: parse("element_link_xml")?,
            timer: parse("element_timer_xml")?,
            countdown: windows("clock_base_xml")?,
            bonus_rare: parse("bonus_rare_promo_xml")?,
        })
    }
}

pub struct PagesLayouts {
    pub window: Layout,
    pub style_sheet: ui::html::StyleSheet,
}

impl PagesLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>, text: impl Fn(&str) -> Result<String, String>) -> Result<Self, String> {
        Ok(Self { window: parse("habbopedia_xml")?, style_sheet: ui::html::StyleSheet::parse(&text("habbopedia_css")?) })
    }
}

pub struct FloorPlanLayouts {
    pub editor: Layout,
    pub import_export: Layout,
}

impl FloorPlanLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self { editor: parse("floor_plan_editor_bc_xml")?, import_export: parse("floor_plan_export_import_xml")? })
    }
}

pub struct NameChangeLayouts {
    pub paid: Layout,
    pub welcome: Layout,
    pub selection: Layout,
    pub confirmation: Layout,
    pub suggestion: Layout,
}

impl NameChangeLayouts {
    pub fn load(editor: impl Fn(&str) -> Result<Layout, String>, help: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            paid: editor("avatar_editor_paid_name_change")?,
            welcome: help("welcome_name_change_xml")?,
            selection: help("welcome_name_selection_xml")?,
            confirmation: help("welcome_name_confirmation_xml")?,
            suggestion: help("welcome_name_suggestion_item_xml")?,
        })
    }
}

pub struct GroupManageLayouts {
    pub window: Layout,
    pub badge_editor: Layout,
    pub badge_layer: Layout,
    pub part_item: Layout,
    pub color_item: Layout,
    pub created: Layout,
}

impl GroupManageLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            window: parse("group_management_window")?,
            badge_editor: parse("badge_editor")?,
            badge_layer: parse("badge_layer")?,
            part_item: parse("badge_part_item")?,
            color_item: parse("badge_color_item")?,
            created: parse("group_created_window")?,
        })
    }
}

pub struct DailyTaskLayouts {
    pub window: Layout,
    pub unclaimed: Layout,
}

impl DailyTaskLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self { window: parse("daily_tasks_xml")?, unclaimed: parse("dailytasks_unclaimed_xml")? })
    }
}

pub struct RewardTrackLayouts {
    pub window: Layout,
    pub confirmation: Layout,
}

impl RewardTrackLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self { window: parse("reward_track_main_xml")?, confirmation: parse("reward_track_premium_purchase_confirmation_xml")? })
    }
}

pub struct ForumLayouts {
    pub window: Layout,
    pub forum_item: Layout,
    pub thread_item: Layout,
    pub message_item: Layout,
    pub compose: Layout,
    pub settings: Layout,
}

impl ForumLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            window: parse("groupforum_main_view_xml")?,
            forum_item: parse("groupforum_forum_list_item_xml")?,
            thread_item: parse("groupforum_thread_list_item_xml")?,
            message_item: parse("groupforum_message_list_item_xml")?,
            compose: parse("groupforum_compose_message_xml")?,
            settings: parse("groupforum_forum_settings_xml")?,
        })
    }
}

pub struct EffectsLayouts {
    pub widget: Layout,
    pub selected: Layout,
    pub unselected: Layout,
    pub inactive: Layout,
}

impl EffectsLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            widget: parse("effects_widget")?,
            selected: parse("memenu_effect_selected")?,
            unselected: parse("memenu_effect_unselected")?,
            inactive: parse("memenu_effect_inactive")?,
        })
    }
}

pub struct CameraLayouts {
    pub finder: Layout,
    pub lab: Layout,
    pub filter_button: Layout,
    pub type_button: Layout,
    pub purchase: Layout,
    pub thumbnail: Layout,
    pub photo: Layout,
}

impl CameraLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            finder: parse("camera_interface_xml")?,
            lab: parse("camera_editor_xml")?,
            filter_button: parse("camera_filterbutton_xml")?,
            type_button: parse("camera_typebutton_xml")?,
            purchase: parse("photo_purchase_confirmation_xml")?,
            thumbnail: parse("iro_room_thumbnail_camera_xml")?,
            photo: parse("stories_image_widget_xml")?,
        })
    }
}

pub struct GiftLayouts {
    pub present: Layout,
    pub present_opened: Layout,
    pub ecotron_box: Layout,
    pub furnimatic_box: Layout,
    pub pet_package: Layout,
    pub pet_package_unknown: Layout,
    pub credit_redeem: Layout,
}

impl GiftLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            present: parse("packagecard_new")?,
            present_opened: parse("packagecard_new_opened")?,
            ecotron_box: parse("ecotronbox_card")?,
            furnimatic_box: parse("ecotronbox_card_furnimatic")?,
            pet_package: parse("petpackage")?,
            pet_package_unknown: parse("petpackage_new")?,
            credit_redeem: parse("credit_redeem")?,
        })
    }
}

pub struct MysteryBoxLayouts {
    pub menu: Layout,
    pub waiting: Layout,
    pub reward: Layout,
    pub tracker: Layout,
}

impl MysteryBoxLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("mysterybox_menu")?,
            waiting: parse("mystery_box_open_dialog")?,
            reward: parse("mystery_box_reward")?,
            tracker: parse("mystery_box_toolbar_extension")?,
        })
    }
}
