pub mod client_alert;
pub mod client_assistant;
pub mod client_disconnect;
pub mod client_exit;
pub mod client_demo;
pub mod client_graphics;
pub mod client_language;
pub mod client_hints;
pub mod client_hud;
pub mod client_loading;
pub mod client_login;
pub mod client_login_flow;
pub mod client_motion;
pub mod client_pages;
pub mod client_plugins;
pub mod client_presence;
pub mod client_stats;
pub mod client_toolbar;
pub mod client_update;
pub mod game_achievements;
pub mod game_area_hide;
pub mod game_avatar;
pub mod game_camera;
pub mod game_campaign;
pub mod game_catalog;
pub mod game_chat;
pub mod game_club;
pub mod game_collectibles;
pub mod game_floor_plan;
pub mod game_friend;
pub mod game_furni;
pub mod game_group;
pub mod game_habbicons;
pub mod game_help;
pub mod game_hotel_view;
pub mod game_infostand;
pub mod game_inventory;
pub mod game_messenger;
pub mod game_moderation;
pub mod game_name_change;
pub mod game_navigator;
pub mod game_notifications;
pub mod game_nux;
pub mod game_offers;
pub mod game_pet;
pub mod game_phone;
pub mod game_purse;
pub mod game_quests;
pub mod game_room;
pub mod game_session;
pub mod game_settings;
pub mod game_snowwar;
pub mod game_sound;
pub mod game_talent;
pub mod game_tracking;
pub mod game_walk;
pub mod game_wired;

use crate::host::Modules;

pub fn register(modules: &mut Modules) {
    modules
        .register::<client_alert::Alerts>()
        .register::<client_disconnect::Disconnect>()
        .register::<client_exit::ExitConfirm>()
        .register::<client_update::UpdateWindows>()
        .register::<client_update::entrance::UpdateEntrance>()
        .register::<client_demo::Demo>()
        .register::<client_hud::Hud>()
        .register::<client_hints::Hints>()
        .register::<client_presence::Presence>()
        .register::<client_stats::PerfOverlay>()
        .register::<client_graphics::SoftwareNotice>()
        .register::<client_graphics::SlowLights>()
        .register::<client_graphics::NewLights>()
        .register::<client_language::Languages>()
        .register::<client_assistant::AssistantChoice>()
        .register::<game_tracking::Tracking>()
        .register::<client_loading::LoadingScreen>()
        .register::<client_loading::skeleton::LoadingSkeleton>()
        .register::<client_login::Login>()
        .register::<client_login_flow::LoginFlow>()
        .register::<client_toolbar::Toolbar>()
        .register::<client_toolbar::me_menu::MeMenu>()
        .register::<client_toolbar::prog_menu::ProgMenu>()
        .register::<client_toolbar::licenses::Licenses>()
        .register::<client_motion::Motions>()
        .register::<client_pages::Pages>()
        .register::<game_friend::bar::FriendBarModule>()
        .register::<game_friend::list::FriendList>()
        .register::<game_friend::menu::FriendMenus>()
        .register::<game_friend::room_request::RoomRequests>()
        .register::<game_messenger::Messenger>()
        .register::<game_navigator::Navigator>()
        .register::<game_room::Room>()
        .register::<game_room::tools::RoomTools>()
        .register::<game_room::settings::RoomSettings>()
        .register::<game_floor_plan::FloorPlanEditor>()
        .register::<game_purse::Purse>()
        .register::<game_settings::Settings>()
        .register::<game_room::event::RoomEvent>()
        .register::<game_room::raid_protection::RaidProtection>()
        .register::<game_room::word_filter::RoomWordFilter>()
        .register::<game_room::doorbell::RoomDoorbell>()
        .register::<game_room::queue::RoomQueues>()
        .register::<game_room::spectator::SpectatorFrame>()
        .register::<game_room::poll::Polls>()
        .register::<game_room::word_quiz::WordQuiz>()
        .register::<game_room::year_show::YearShow>()
        .register::<game_room::help_bubble::HelpBubbles>()
        .register::<game_avatar::effects::Effects>()
        .register::<game_avatar::switcher::AvatarSwitcher>()
        .register::<game_room::chooser::RoomChooser>()
        .register::<game_room::chooser::area::FurniAreaMenu>()
        .register::<game_room::color::RoomColor>()
        .register::<game_room::effects::RoomEffects>()
        .register::<game_furni::FurniLayer>()
        .register::<game_furni::context_menu::FurniContextMenu>()
        .register::<game_furni::label::FurniLabelWidget>()
        .register::<game_furni::high_score::HighScoreDisplay>()
        .register::<game_furni::present::Presents>()
        .register::<game_furni::ecotron_box::EcotronBoxes>()
        .register::<game_furni::pet_package::PetPackages>()
        .register::<game_furni::credit::CreditFurniDialog>()
        .register::<game_furni::mystery_box::MysteryBoxes>()
        .register::<game_furni::dimmer::Dimmer>()
        .register::<game_furni::background_color::BackgroundColor>()
        .register::<game_furni::stack_height::StackHeight>()
        .register::<game_furni::mannequin::Mannequins>()
        .register::<game_furni::trophy::Trophies>()
        .register::<game_furni::mystery_trophy::MysteryTrophies>()
        .register::<game_furni::recolor::Recolor>()
        .register::<game_furni::requirements::MissingRequirements>()
        .register::<game_furni::friend_furni::FriendFurni>()
        .register::<game_furni::effect_box::EffectBoxes>()
        .register::<game_furni::clothing_change::ClothingChange>()
        .register::<game_furni::rent_confirmation::RentConfirmation>()
        .register::<game_furni::rentable_space::RentableSpaces>()
        .register::<game_furni::links::FurniLinks>()
        .register::<game_furni::teleport_relink::TeleportRelinks>()
        .register::<game_furni::video::VideoDisplays>()
        .register::<game_furni::placeholder::Placeholders>()
        .register::<game_furni::crafting::Crafting>()
        .register::<game_area_hide::AreaHide>()
        .register::<game_furni::stickies::Stickies>()
        .register::<game_hotel_view::HotelView>()
        .register::<game_infostand::Infostand>()
        .register::<game_catalog::Catalog>()
        .register::<game_catalog::builders_club::BuildersClubModule>()
        .register::<game_catalog::earnings::Earnings>()
        .register::<game_catalog::collectible_order::CollectibleOrders>()
        .register::<game_catalog::special_items::SpecialItems>()
        .register::<game_catalog::dragon_adoption::DragonAdoption>()
        .register::<game_catalog::special::SpecialPages>()
        .register::<game_collectibles::Collectibles>()
        .register::<game_collectibles::reward_box::RewardBoxes>()
        .register::<game_snowwar::SnowWarGame>()
        .register::<game_snowwar::arena::Arena>()
        .register::<game_snowwar::chat_input::ChatInput>()
        .register::<game_snowwar::main_window::MainWindowView>()
        .register::<game_snowwar::ending::Ending>()
        .register::<game_snowwar::hud::MatchHud>()
        .register::<game_snowwar::leaderboard::Leaderboard>()
        .register::<game_snowwar::tokens::TokenPurchase>()
        .register::<game_offers::Offers>()
        .register::<game_offers::rewards::OfferRewards>()
        .register::<game_club::Club>()
        .register::<game_club::center::ClubCenter>()
        .register::<game_club::extension::Extension>()
        .register::<game_club::promotions::ClubPromotions>()
        .register::<game_club::gift_notification::GiftNotification>()
        .register::<game_club::benefits::Benefits>()
        .register::<game_club::required::ClubRequired>()
        .register::<game_inventory::Inventory>()
        .register::<game_achievements::Achievements>()
        .register::<game_achievements::resolution::Resolutions>()
        .register::<game_quests::Quests>()
        .register::<game_quests::daily_tasks::DailyTasks>()
        .register::<game_quests::reward_track::RewardTrackModule>()
        .register::<game_quests::seasonal_calendar::SeasonalCalendar>()
        .register::<game_quests::room_competition::RoomCompetition>()
        .register::<game_campaign::Campaigns>()
        .register::<game_talent::Talents>()
        .register::<game_talent::track::Track>()
        .register::<game_talent::level_up::LevelUp>()
        .register::<game_talent::promo::TalentPromo>()
        .register::<game_talent::citizenship::CitizenshipWelcome>()
        .register::<game_avatar::Avatars>()
        .register::<game_avatar::menu::AvatarMenu>()
        .register::<game_avatar::decorating::Decorating>()
        .register::<game_avatar::editor::AvatarEditor>()
        .register::<game_avatar::bot_skills::BotSkills>()
        .register::<game_pet::products::PetProducts>()
        .register::<game_pet::breeding::PetBreedings>()
        .register::<game_pet::rename::PetRename>()
        .register::<game_pet::seed::PlantSeeds>()
        .register::<game_session::Session>()
        .register::<game_sound::SoundManager>()
        .register::<game_sound::playlist_editor::PlaylistEditor>()
        .register::<game_walk::Walk>()
        .register::<game_furni::wall_items::WallItems>()
        .register::<game_wired::Wired>()
        .register::<game_wired::effects::WiredEffectsModule>()
        .register::<game_wired::environment::WiredEnvironment>()
        .register::<game_wired::menu::WiredMenu>()
        .register::<game_wired::variable_fx::VariableFx>()
        .register::<game_wired::leaderboard::VariableLeaderboards>()
        .register::<game_wired::dialogs::WiredDialogs>()
        .register::<game_wired::rewards::WiredRewards>()
        .register::<game_wired::contracts::WiredContracts>()
        .register::<game_wired::chests::Chests>()
        .register::<game_wired::link::WiredLink>()
        .register::<game_wired::cinematics::Cinematics>()
        .register::<game_navigator::doorbell::Doorbell>()
        .register::<game_navigator::password::RoomPassword>()
        .register::<game_navigator::room_limit::RoomLimit>()
        .register::<game_navigator::enforce_category::EnforceCategory>()
        .register::<game_chat::Chat>()
        .register::<game_chat::history::ChatHistory>()
        .register::<game_chat::typing::ChatTyping>()
        .register::<game_chat::screenshot::ChatScreenshot>()
        .register::<game_chat::screenshot::window::ScreenshotWindow>()
        .register::<game_chat::translate::ChatTranslate>()
        .register::<game_group::info::Groups>()
        .register::<game_group::manage::GroupManage>()
        .register::<game_group::badge_leaderboard::BadgeLeaderboard>()
        .register::<game_group::forums::Forums>()
        .register::<game_group::invitations::Invitations>()
        .register::<game_group::invite_friends::InviteFriends>()
        .register::<game_name_change::NameChange>()
        .register::<game_phone::PhoneVerification>()
        .register::<game_nux::NewUsers>()
        .register::<game_nux::onboarding::Onboarding>()
        .register::<game_habbicons::HabbiconsModule>()
        .register::<game_notifications::Notifications>()
        .register::<game_notifications::new_feature::NewFeatures>()
        .register::<game_notifications::safety_lock::SafetyLock>()
        .register::<game_notifications::epic_popup::EpicPopup>()
        .register::<game_help::Help>()
        .register::<game_help::booklets::Booklets>()
        .register::<game_help::quiz::QuizWindow>()
        .register::<game_help::guide::Guide>()
        .register::<game_help::pending::Pending>()
        .register::<game_help::tour::TourPopup>()
        .register::<game_help::sanctions::Sanctions>()
        .register::<game_help::report_status::ReportStatus>()
        .register::<game_help::welcome::WelcomeScreen>()
        .register::<game_moderation::Moderation>()
        .register::<game_moderation::panel::ModeratorPanel>()
        .register::<game_moderation::issues::Issues>()
        .register::<game_moderation::users::UserTools>()
        .register::<game_moderation::rooms::RoomTools>()
        .register::<game_moderation::visits::Visits>()
        .register::<game_moderation::chatlog::Chatlogs>()
        .register::<game_moderation::classification::Classification>()
        .register::<game_moderation::staff_tool::StaffTool>()
        .register::<game_furni::external_image::WallPhotos>()
        .register::<game_camera::Camera>()
        .register::<game_camera::thumbnail::RoomThumbnailCamera>();
    modules.register::<client_plugins::Plugins>().register::<client_plugins::catalogue::Catalogue>();
}
