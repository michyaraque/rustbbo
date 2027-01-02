use std::sync::Arc;

use assets::gamedata::Gamedata;
use proto::messages::UnitKind;
use proto::protocol::Protocol;
use render::Lights;
use ui::edit::Selection;

use crate::content::ClientContent;
use crate::engine::assets::AssetStore;
use crate::engine::options::{Display, Lent, RoomLighting, Switch};
use crate::engine::pick::{Hits, Target};
use crate::engine::text::TextCache;
use crate::modules::game_avatar::Units;
use crate::modules::game_chat::translate::engine::Settings as Translation;
use crate::modules::game_furni::FurniRegistry;
use crate::modules::game_room::RoomView;
use crate::modules::game_settings::{Preferences, UiFlag};
use crate::modules::game_sound::SoundStatus;

use super::{
    ChatStyleState, Focus, HudLayout, Loading, Me, Modifiers, Net, Placement, PlacingUnit, Screen, Settings, Stats, WiredPermissions,
};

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
    pub selection_from_user_chooser: bool,
    pub ui: ui::window::Frame,
    pub me: Option<Me>,
    pub furni: FurniRegistry,
    pub furni_filters: FurniFilters,
    pub holder_highlights: crate::scene::holder_highlight::HolderHighlights,
    pub chooser: crate::scene::chooser_highlight::ChooserHighlight,
    pub dressing: crate::scene::dressing::Dressing,
    pub lent: Lent,
    pub wired_effects: crate::wired::effects::WiredEffects,
    pub cinematic: crate::wired::cinematic::Cinematic,
    pub spectator: crate::session::spectator::Spectator,
    pub spotlight: crate::widgets::spotlight::Spotlight,
    pub rests_lights: bool,
    pub quiet_placing: Option<Placement>,
    pub floor_draft: Option<crate::modules::game_floor_plan::draft::Draft>,
    pub wired_environment: proto::messages::WiredEnvironment,
    pub wired_clicks: crate::wired::clicks::WiredClicks,
    pub wired_style: crate::modules::game_wired::style::Preference,
    pub compositions: crate::engine::compose::Compositions,
    pub capture: crate::scene::capture::RoomCapture,
    pub darkroom: crate::scene::darkroom::Darkroom,
    pub furni_labels: crate::modules::game_furni::furni_labels::FurniLabels,
    pub area_selection: crate::scene::area_selection::AreaSelection,
    pub wired_permissions: WiredPermissions,
    pub placing: Option<Placement>,
    pub placing_unit: Option<PlacingUnit>,
    pub placing_class: String,
    pub placing_look: super::CarriedLook,
    pub purchase_ghost: Option<crate::scene::placement::PurchaseGhost>,
    pub menus_minimized: bool,
    pub social: crate::session::social::Social,
    pub badge_limits: crate::session::badges::PointLimits,
    pub hud: HudLayout,
    pub hidden_parts: super::HiddenParts,
    pub unlocked_windows: super::UnlockedWindows,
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
    pub home_room: i32,
    pub wallet: crate::session::wallet::Wallet,
    pub unseen: crate::session::unseen::UnseenItems,
    pub pending: crate::session::pending::Pending,
    pub owned_furni: crate::session::owned_furni::OwnedFurni,
    pub recycling: crate::session::recycler::Recycling,
    pub habbicons: crate::habbicons::Habbicons,
    pub stacked_additions: crate::scene::stacked_additions::StackedAdditions,
    pub room_settings: Option<crate::modules::game_avatar::menu::RoomSettings>,
    pub chat_block: crate::chat::block::ChatBlock,
    pub chat_dress: crate::chat::dress::ChatDress,
    pub chat_history: crate::modules::game_chat::history::HistoryBuffer,
    pub added_commands: Vec<crate::modules::game_chat::commands::Added>,
    pub sent_lines: crate::chat::lag::SentLines,
    pub exit: Option<Exit>,
    pub raise_window: bool,
    pub clipboard: Option<String>,
    pub leaderboard_edit: Option<crate::modules::game_wired::leaderboard_edit::LeaderboardEdit>,
    pub wired_variables: crate::modules::game_wired::variables::Synchronizer,
    pub wired_values: crate::wired::values::WiredValues,
    pub wired_setups: crate::wired::setup::WiredSetups,
    pub wired_variable_history: crate::modules::game_wired::varpick::History,
    pub variable_fx_assets: Option<std::rc::Rc<crate::modules::game_wired::variable_fx::assets::FxAssets>>,
    pub avatar_effects: crate::modules::game_avatar::avatar_effects::AvatarEffects,
    pub moderation: crate::modules::game_moderation::state::ModerationState,
    pub builders_club: crate::session::builders_club::BuildersClub,
    pub snow_war: crate::modules::game_snowwar::SnowWar,
    pub club: crate::session::club::Club,
    pub translation: crate::modules::game_chat::translate::engine::Translation,
    pub additions: crate::additions::Additions,
    pub language: Option<&'static str>,
    pub assistant: crate::assistant::Assistant,
    pub shared_tools: Vec<crate::modules::client_plugins::shared::SharedTool>,
    pub plugin_shop: plugins::api::PluginSearch,
}

#[derive(Clone)]
pub struct Boot {
    pub protocol: Arc<Protocol>,
    pub addresses: Arc<crate::modules::client_login::addresses::Addresses>,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Login,
    SwitchAvatar,
    Failed,
}

#[derive(Debug, Default)]
pub struct FurniFilters {
    pub floor: ahash::AHashMap<i32, &'static render::Filter>,
    pub wall: ahash::AHashMap<i32, &'static render::Filter>,
}

impl State {
    pub fn language_hotel(&self) -> Option<&str> {
        self.language.or(self.net.hotel.as_deref())
    }

    fn draws_with_processor(&self) -> bool {
        self.stats.adapter.as_ref().is_some_and(|adapter| adapter.is_software())
    }

    fn lacks_lights(&self) -> bool {
        self.stats.adapter.as_ref().is_some_and(|adapter| adapter.lights == Lights::Missing)
    }

    pub fn refuses_lights(&self) -> bool {
        self.lacks_lights() || self.draws_with_processor()
    }

    pub fn lighting(&self) -> RoomLighting {
        if self.lacks_lights() {
            return RoomLighting::Off;
        }
        self.options.display.lighting.unwrap_or(if self.rests_lights || self.draws_with_processor() {
            RoomLighting::Off
        } else {
            RoomLighting::Soft
        })
    }

    pub fn shows_chat_input(&self) -> bool {
        self.cinematic.shows_chat_input() && !self.spectator.is_watching()
    }

    pub fn chat_scale(&self) -> f64 {
        self.chat_dress.scale.unwrap_or_else(|| crate::modules::game_chat::bubble::font_scale(self.chat_style.font_mode))
    }

    pub fn is_decorating(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.decorating)
    }

    pub fn is_playing_game(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.playing_game || self.wired_clicks.walks_behind_users())
    }

    pub fn is_on(&self, switch: Switch) -> bool {
        self.lent.of(switch).unwrap_or_else(|| self.is_chosen(switch))
    }

    fn is_chosen(&self, switch: Switch) -> bool {
        let translation = self.translation.own();
        match switch {
            Switch::Vsync => self.options.display.vsync,
            Switch::Performance => self.options.display.performance,
            Switch::MuteInBackground => self.options.audio.mute_in_background,
            Switch::Translator => translation.enabled,
            Switch::Incoming => translation.incoming,
            Switch::Outgoing => translation.outgoing,
            Switch::CameraFollow => !self.preferences.camera_follow_disabled,
            Switch::ClickThrough => self.options.click_through_avatars,
            Switch::WiredWarning => !self.preferences.has_flag(UiFlag::WiredWarningIgnored),
            Switch::Invites => !self.preferences.room_invites_ignored,
            Switch::KeepPrevious => self.options.updates.keep_previous,
        }
    }

    pub fn display(&self) -> Display {
        Display { vsync: self.is_on(Switch::Vsync), ..self.options.display }
    }

    pub fn wear_translation(&mut self) {
        let (enabled, incoming, outgoing) = (self.is_on(Switch::Translator), self.is_on(Switch::Incoming), self.is_on(Switch::Outgoing));
        self.translation.wear(Translation { enabled, incoming, outgoing, ..self.translation.own() });
    }

    pub fn show_performance(&mut self, is_shown: bool) {
        self.lent.end(Switch::Performance);
        self.options.display.performance = is_shown;
    }

    pub fn clickable(&self, target: Target) -> bool {
        self.cinematic.clickable(target) && self.wired_clicks.clickable(target)
    }

    pub fn passes_clicks(&self, target: Target) -> bool {
        self.is_on(Switch::ClickThrough)
            && self.modifiers.none()
            && self.placing.is_none()
            && !self.is_playing_game()
            && !self.dressing.stops_clicks(target)
            && matches!(target, Target::Unit(index) if self.units.get(index).is_some_and(|unit| unit.info.kind == UnitKind::User))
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

    pub fn room_gets_wheel(&self, x: f32, y: f32) -> bool {
        !self.ui.blocks_room_wheel(x as i32, y as i32)
    }
}
