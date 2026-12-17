use proto::messages::FloodFilter;

use super::*;

fn original() -> RoomSettingsData {
    RoomSettingsData {
        room_id: 7,
        name: "Old".into(),
        description: String::new(),
        door: DoorMode::Open,
        category_id: 2,
        maximum_visitors: 25,
        maximum_visitors_limit: 50,
        tags: Vec::new(),
        trade_mode: 0,
        allow_pets: false,
        allow_food_consume: false,
        allow_walk_through: false,
        hide_walls: false,
        wall_thickness: 0,
        floor_thickness: 0,
        flood_filter: FloodFilter::Normal,
        leave_on_door_tile: true,
        idle_sleep: false,
        idle_sleep_timeout: 0,
        idle_autokick: false,
        idle_autokick_timeout: 0,
        mute_all_pets: false,
        moderation: RoomModerationSettings::default(),
        hidden_by_builders_club: false,
    }
}

fn values() -> FormValues {
    FormValues {
        name: "New".into(),
        tags: ["#green".into(), "blue".into()],
        wall_index: Some(0),
        floor_index: Some(3),
        flood_index: Some(2),
        ..FormValues::default()
    }
}

#[test]
fn save_maps_selections_and_strips_hash_tags() {
    let save = values().build(&original(), false).unwrap();
    assert_eq!(save.name, "New");
    assert_eq!(save.tags, ["green", "blue"]);
    assert_eq!((save.wall_thickness, save.floor_thickness, save.flood_filter), (-2, 1, 2));
    assert_eq!((save.category_id, save.maximum_visitors, save.door), (2, 25, 0));
    assert!(save.leave_on_door_tile);
}

#[test]
fn passwords_must_match_and_empty_keeps_the_old_one() {
    let mut v = FormValues { door: Some(DoorMode::Password), password: "abc".into(), password_confirm: "abd".into(), ..values() };
    let error = v.build(&original(), false).unwrap_err();
    assert_eq!((error.tab, error.field), (Tab::AccessRights, Field::PasswordConfirm));
    v.password_confirm = "abc".into();
    assert_eq!(v.build(&original(), false).unwrap().password.as_deref(), Some("abc"));
    v.password.clear();
    v.password_confirm.clear();
    assert_eq!(v.build(&original(), false).unwrap().password, None);
}

#[test]
fn idle_timeouts_follow_the_reference_limits() {
    let mut v = FormValues { idle_sleep: true, idle_sleep_text: "20".into(), ..values() };
    assert_eq!(v.build(&original(), true).unwrap_err().field, Field::IdleSleepTimeout);
    assert!(v.build(&original(), false).is_ok());
    v.idle_sleep_text = "60".into();
    v.idle_autokick = true;
    v.idle_autokick_text = "70".into();
    let error = v.build(&original(), true).unwrap_err();
    assert_eq!(error.message, "${navigator.roomsettings.idle_autokick_timeout.offset.invalid}");
    assert!(!v.behaviour_ready(true));
    v.idle_autokick_text = "90".into();
    let save = v.build(&original(), true).unwrap();
    assert_eq!((save.idle_sleep_timeout, save.idle_autokick_timeout), (60, 90));
    assert!(v.behaviour_ready(true));
}

#[test]
fn helpers_match_the_reference() {
    assert_eq!([-2, -1, 0, 1, 5].map(thickness_index), [0, 1, 2, 3, 2]);
    assert_eq!(parse_positive_timeout(" 45 "), 45);
    assert_eq!(parse_positive_timeout("4a"), -1);
    assert_eq!(parse_positive_timeout("0"), -1);
    assert_eq!(visitor_options(25, false), ((10..=50).step_by(5).collect(), 3));
    assert_eq!(visitor_options(100, false).1, 9);
    assert_eq!(visitor_options(100, false).0.last(), Some(&50));
    assert_eq!(visitor_options(75, true).1, 13);
    assert_eq!(moderation_levels(false, true).len(), 3);
    assert_eq!(moderation_levels(true, false).len(), 4);
    assert_eq!(Field::IdleSleepTimeout.accept("1a2345678"), "12345");
    assert_eq!(tag_text(Some(&"x".to_string())), "#x");
    assert_eq!(Tab::from_id(3), Some(Tab::RoomRights));
}
