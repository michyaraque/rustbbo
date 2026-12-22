use ui::layout::Layout;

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
    pub product_extra: Layout,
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
