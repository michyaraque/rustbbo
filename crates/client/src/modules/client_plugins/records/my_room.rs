use plugins::api::{Mood, RoomSettings, Trading, WhoCan};
use plugins::color::Color;
use plugins::events::Moods;
use plugins::rooms::Door;
use proto::messages::{
    DimmerPreset, DoorMode, ModerationLevel, RoomDimmerPresets, RoomModerationSettings, RoomSettingsData, SaveRoomSettings,
};

use super::navigator::door;
use crate::modules::client_plugins::people::count;
use crate::modules::game_room::settings::visitor_options;

const MOST_TAGS: usize = 2;
const TAG_MARK: char = '#';
const WHOLE_ROOM: i32 = 1;
const BACKGROUND_ONLY: i32 = 2;
const LEAST_BRIGHTNESS: u8 = 76;

fn who_can(level: ModerationLevel) -> WhoCan {
    match level {
        ModerationLevel::None => WhoCan::Owner,
        ModerationLevel::UsersWithRights => WhoCan::WithRights,
        ModerationLevel::All => WhoCan::Everybody,
        ModerationLevel::GroupAdmins => WhoCan::GroupAdmins,
        ModerationLevel::GroupAdminsAndRights => WhoCan::GroupAdminsAndRights,
    }
}

fn level(who: WhoCan) -> ModerationLevel {
    match who {
        WhoCan::WithRights => ModerationLevel::UsersWithRights,
        WhoCan::Everybody => ModerationLevel::All,
        WhoCan::GroupAdmins => ModerationLevel::GroupAdmins,
        WhoCan::GroupAdminsAndRights => ModerationLevel::GroupAdminsAndRights,
        _ => ModerationLevel::None,
    }
}

fn trading(mode: i32) -> Trading {
    match mode {
        1 => Trading::WithRights,
        2 => Trading::Everybody,
        _ => Trading::Nobody,
    }
}

fn trade_mode(trading: Trading) -> i32 {
    match trading {
        Trading::WithRights => 1,
        Trading::Everybody => 2,
        _ => 0,
    }
}

pub fn settings(data: &RoomSettingsData) -> RoomSettings {
    RoomSettings {
        room: data.room_id,
        name: data.name.clone(),
        description: data.description.clone(),
        tags: data.tags.clone(),
        door: door(data.door),
        password: None,
        most_users: data.maximum_visitors,
        trading: trading(data.trade_mode),
        allows_pets: data.allow_pets,
        allows_pets_to_eat: data.allow_food_consume,
        mutes_pets: data.mute_all_pets,
        allows_walking_through: data.allow_walk_through,
        hides_walls: data.hide_walls,
        who_can_mute: who_can(data.moderation.who_can_mute),
        who_can_kick: who_can(data.moderation.who_can_kick),
        who_can_ban: who_can(data.moderation.who_can_ban),
    }
}

fn door_mode(wanted: Door, known: DoorMode) -> DoorMode {
    match wanted {
        Door::Open => DoorMode::Open,
        Door::Doorbell => DoorMode::Doorbell,
        Door::Password => DoorMode::Password,
        Door::Invisible => DoorMode::Invisible,
        _ => known,
    }
}

/// One of the numbers its window offers.
fn visitors(wanted: i32, known: i32, has_club: bool) -> i32 {
    if wanted == known {
        return known;
    }
    let (options, _) = visitor_options(known, has_club);
    options.into_iter().min_by_key(|option| (i64::from(*option) - i64::from(wanted)).abs()).unwrap_or(known)
}

/// What the window of the settings would send with these. What a plugin does not see stays as it was.
pub fn saved(known: &RoomSettingsData, wanted: &RoomSettings, has_club: bool) -> SaveRoomSettings {
    let door = door_mode(wanted.door, known.door);
    let tags = wanted.tags.iter().map(|tag| tag.trim_start_matches(TAG_MARK)).filter(|tag| !tag.is_empty());
    SaveRoomSettings {
        room_id: known.room_id,
        name: wanted.name.clone(),
        description: wanted.description.clone(),
        door: door.to_wire(),
        password: wanted.password.clone().filter(|password| door == DoorMode::Password && !password.is_empty()),
        maximum_visitors: visitors(wanted.most_users, known.maximum_visitors, has_club),
        category_id: known.category_id,
        tags: tags.take(MOST_TAGS).map(str::to_owned).collect(),
        trade_mode: if wanted.trading == trading(known.trade_mode) { known.trade_mode } else { trade_mode(wanted.trading) },
        allow_pets: wanted.allows_pets,
        allow_food_consume: wanted.allows_pets_to_eat,
        allow_walk_through: wanted.allows_walking_through,
        hide_walls: wanted.hides_walls,
        wall_thickness: known.wall_thickness,
        floor_thickness: known.floor_thickness,
        moderation: RoomModerationSettings {
            who_can_mute: level(wanted.who_can_mute),
            who_can_kick: level(wanted.who_can_kick),
            who_can_ban: level(wanted.who_can_ban),
        },
        flood_filter: known.flood_filter.wire(),
        leave_on_door_tile: known.leave_on_door_tile,
        idle_sleep: known.idle_sleep,
        idle_sleep_timeout: known.idle_sleep_timeout,
        idle_autokick: known.idle_autokick,
        idle_autokick_timeout: known.idle_autokick_timeout,
        mute_all_pets: wanted.mutes_pets,
    }
}

pub fn moods(found: &RoomDimmerPresets) -> Moods {
    let all = found.presets.iter().map(|preset| Mood {
        place: count(preset.id),
        color: Color::of(preset.color),
        brightness: preset.brightness.clamp(0, i32::from(u8::MAX)) as u8,
        only_background: preset.effect == BACKGROUND_ONLY,
        keeps_furni_lights: preset.keeps_furni_lights,
    });
    Moods { is_on: found.is_on, chosen: count(found.selected), all: all.collect() }
}

/// The light as the window of the dimmer sends it. Nothing when it keeps none in that place.
pub fn preset(mood: Mood, places: u32) -> Option<DimmerPreset> {
    let id = i32::try_from(mood.place).ok().filter(|_| (1..=places).contains(&mood.place))?;
    Some(DimmerPreset {
        id,
        effect: if mood.only_background { BACKGROUND_ONLY } else { WHOLE_ROOM },
        color: mood.color.number(),
        brightness: i32::from(mood.brightness.max(LEAST_BRIGHTNESS)),
        keeps_furni_lights: mood.keeps_furni_lights,
    })
}

#[cfg(test)]
mod tests {
    use proto::messages::FloodFilter;

    use super::*;

    fn data() -> RoomSettingsData {
        RoomSettingsData {
            room_id: 7,
            name: "Workshop".into(),
            description: String::new(),
            door: DoorMode::FriendsOnly,
            category_id: 3,
            maximum_visitors: 25,
            maximum_visitors_limit: 50,
            tags: vec!["build".into()],
            trade_mode: 2,
            allow_pets: true,
            allow_food_consume: false,
            allow_walk_through: false,
            hide_walls: false,
            wall_thickness: -1,
            floor_thickness: 1,
            flood_filter: FloodFilter::from_wire(1),
            leave_on_door_tile: true,
            idle_sleep: true,
            idle_sleep_timeout: 300,
            idle_autokick: false,
            idle_autokick_timeout: 0,
            mute_all_pets: false,
            moderation: RoomModerationSettings { who_can_mute: ModerationLevel::GroupAdmins, ..Default::default() },
            hidden_by_builders_club: false,
        }
    }

    #[test]
    fn what_a_plugin_does_not_touch_is_saved_as_it_was() {
        let known = data();
        let save = saved(&known, &settings(&known), false);
        assert_eq!((save.door, save.maximum_visitors, save.trade_mode, save.wall_thickness), (known.door.to_wire(), 25, 2, -1));
        assert_eq!((save.tags, save.moderation, save.idle_sleep_timeout, save.password), (known.tags, known.moderation, 300, None));
    }

    #[test]
    fn only_what_its_window_offers_is_saved() {
        let known = data();
        let tags = ["#party", "", "games", "more"].map(str::to_owned).to_vec();
        let wanted = RoomSettings { door: Door::Doorbell, password: Some("x".into()), most_users: 900, tags, ..settings(&known) };
        let save = saved(&known, &wanted, false);
        assert_eq!((save.door, save.password, save.maximum_visitors), (DoorMode::Doorbell.to_wire(), None, 50));
        assert_eq!(save.tags, ["party", "games"]);
    }

    #[test]
    fn a_light_goes_to_one_of_the_places_of_the_dimmer() {
        let mood = |place| Mood { place, color: Color::RED, brightness: 10, only_background: true, keeps_furni_lights: false };
        let sent = preset(mood(2), 3).expect("a place it has");
        assert_eq!((sent.id, sent.effect, sent.brightness), (2, BACKGROUND_ONLY, i32::from(LEAST_BRIGHTNESS)));
        assert_eq!((preset(mood(0), 3), preset(mood(4), 3)), (None, None));
    }
}
