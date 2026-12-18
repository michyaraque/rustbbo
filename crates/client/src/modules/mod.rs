pub mod client_alert;
pub mod client_disconnect;
pub mod client_demo;
pub mod client_hud;
pub mod client_loading;
pub mod client_login;
pub mod client_login_flow;
pub mod client_me_menu;
pub mod client_motion;
pub mod client_pages;
pub mod client_prog_menu;
pub mod client_stats;
pub mod client_toolbar;
pub mod game_achievements;
pub mod game_area_hide;
pub mod game_avatar;
pub mod game_avatar_editor;
pub mod game_avatar_menu;
pub mod game_badge_leaderboard;
pub mod game_catalog;
pub mod game_chat;
pub mod game_chat_history;
pub mod game_chat_typing;
pub mod game_floor_plan;
pub mod game_friend_bar;
pub mod game_friend_list;
pub mod game_furni;
pub mod game_furni_context_menu;
pub mod game_furni_label;
pub mod game_group_manage;
pub mod game_groups;
pub mod game_habbicons;
pub mod game_help;
pub mod game_hotel_view;
pub mod game_infostand;
pub mod game_inventory;
pub mod game_messenger;
pub mod game_name_change;
pub mod game_navigator;
pub mod game_notifications;
pub mod game_offers;
pub mod game_purse;
pub mod game_quests;
pub mod game_room;
pub mod game_room_color;
pub mod game_room_event;
pub mod game_room_settings;
pub mod game_room_tools;
pub mod game_session;
pub mod game_settings;
pub mod game_stickies;
pub mod game_sound;
pub mod game_tracking;
pub mod game_variable_fx;
pub mod game_walk;
pub mod game_wall_items;
pub mod game_wired;
pub mod game_wired_effects;
pub mod game_wired_environment;
pub mod game_wired_menu;

use crate::host::Modules;

pub fn register(modules: &mut Modules) {
    modules
        .register::<client_alert::Alerts>()
        .register::<client_disconnect::Disconnect>()
        .register::<client_demo::Demo>()
        .register::<client_hud::Hud>()
        .register::<client_stats::PerfOverlay>()
        .register::<game_tracking::Tracking>()
        .register::<client_loading::LoadingScreen>()
        .register::<client_login::Login>()
        .register::<client_login_flow::LoginFlow>()
        .register::<client_toolbar::Toolbar>()
        .register::<client_me_menu::MeMenu>()
        .register::<client_prog_menu::ProgMenu>()
        .register::<client_motion::Motions>()
        .register::<client_pages::Pages>()
        .register::<game_friend_bar::FriendBarModule>()
        .register::<game_friend_list::FriendList>()
        .register::<game_messenger::Messenger>()
        .register::<game_navigator::Navigator>()
        .register::<game_room::Room>()
        .register::<game_room_tools::RoomTools>()
        .register::<game_room_settings::RoomSettings>()
        .register::<game_floor_plan::FloorPlanEditor>()
        .register::<game_purse::Purse>()
        .register::<game_settings::Settings>()
        .register::<game_room_event::RoomEvent>()
        .register::<game_room_color::RoomColor>()
        .register::<game_furni::FurniLayer>()
        .register::<game_furni_context_menu::FurniContextMenu>()
        .register::<game_furni_label::FurniLabelWidget>()
        .register::<game_area_hide::AreaHide>()
        .register::<game_stickies::Stickies>()
        .register::<game_hotel_view::HotelView>()
        .register::<game_infostand::Infostand>()
        .register::<game_catalog::Catalog>()
        .register::<game_offers::Offers>()
        .register::<game_inventory::Inventory>()
        .register::<game_achievements::Achievements>()
        .register::<game_quests::Quests>()
        .register::<game_avatar::Avatars>()
        .register::<game_avatar_menu::AvatarMenu>()
        .register::<game_avatar_editor::AvatarEditor>()
        .register::<game_session::Session>()
        .register::<game_sound::SoundManager>()
        .register::<game_walk::Walk>()
        .register::<game_wall_items::WallItems>()
        .register::<game_wired::Wired>()
        .register::<game_wired_effects::WiredEffectsModule>()
        .register::<game_wired_environment::WiredEnvironment>()
        .register::<game_wired_menu::WiredMenu>()
        .register::<game_variable_fx::VariableFx>()
        .register::<game_chat::Chat>()
        .register::<game_chat_history::ChatHistory>()
        .register::<game_chat_typing::ChatTyping>()
        .register::<game_groups::Groups>()
        .register::<game_group_manage::GroupManage>()
        .register::<game_badge_leaderboard::BadgeLeaderboard>()
        .register::<game_name_change::NameChange>()
        .register::<game_habbicons::HabbiconsModule>()
        .register::<game_notifications::Notifications>()
        .register::<game_help::Help>();
}
