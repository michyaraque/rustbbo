use proto::wire::Writer;

use crate::engine::Engine;
use crate::host::Settings;
use crate::modules::game_room::Room;

use super::FurniLayer;

#[test]
fn furniture_aliases_reach_the_content_store() {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<FurniLayer>();
    });
    engine.modules.load(&mut engine.state, "game_furni").unwrap();
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    w.int(1).str("chair_a").str("chair_b");
    w.finish();
    engine.modules.packet(&mut engine.state, "FurnitureAliases", &out[6..]);
    assert_eq!(engine.state.assets.aliases.alias("chair_a"), "chair_b");
    assert_eq!(engine.state.assets.aliases.original("chair_b"), "chair_a");
}

#[test]
fn floor_hole_furni_open_a_hole_of_their_size_only_in_the_hole_state() {
    use proto::messages::{FloorObject, StuffData};
    use room::planes::FloorHole;

    let object = |state: &str| FloorObject {
        id: 7,
        type_id: 1,
        x: 3,
        y: 4,
        direction: 2,
        z: 0.0,
        size_z: 0.0,
        extra: 0,
        data: StuffData { state: state.into(), ..StuffData::default() },
        expiry: -1,
        usage_policy: 0,
        owner_id: 1,
        owner_name: String::new(),
        static_class: None,
    };
    let hole = FloorHole { id: 7, x: 3, y: 4, width: 2, height: 1, invert: false };
    assert_eq!(super::registry::floor_hole(7, &object("0"), Some((2, 1))), Some(hole));
    assert_eq!(super::registry::floor_hole(7, &object("1"), Some((2, 1))), None);
    assert_eq!(super::registry::floor_hole(7, &object("0"), None), None);
}

#[test]
fn updates_never_bring_back_furni_that_left_the_room() {
    use crate::modules::game_furni::wall_items::WallItems;

    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<FurniLayer>().register::<WallItems>();
    });
    for name in ["game_furni", "game_furni_wall_items"] {
        engine.modules.load(&mut engine.state, name).unwrap();
    }
    let feed = |engine: &mut Engine, name: &str, f: &dyn Fn(&mut Writer)| {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        engine.modules.packet(&mut engine.state, name, &out[6..]);
    };
    let block = |w: &mut Writer| {
        w.int(7).int(1).int(3).int(4).int(0).str("0.5").str("0.0").int(0).int(0).str("0").int(-1).int(0).int(1);
    };
    feed(&mut engine, "ObjectAdd", &|w| {
        block(w);
        w.str("Tester");
    });
    feed(&mut engine, "ObjectUpdate", &block);
    assert_eq!(engine.state.furni.floor.get(&7).map(|f| f.object.owner_name.as_str()), Some("Tester"));
    feed(&mut engine, "ObjectRemoveMultiple", &|w| {
        w.int(1).int(7).int(0).bool(true);
    });
    feed(&mut engine, "ObjectUpdate", &block);
    assert!(engine.state.furni.floor.is_empty());
    feed(&mut engine, "ItemUpdate", &|w| {
        w.str("8").int(1).str(":w=1,1 l=1,1 l").str("0").int(-1).int(0).int(1);
    });
    assert!(engine.state.furni.wall.is_empty());
}

#[test]
fn the_place_of_what_hangs_is_the_last_one_the_hotel_said() {
    use proto::messages::{WiredMovements, WiredWallItemMove};
    use room::scene::{WallLocation, WallSpot};

    use super::wall_items::WallItems;
    use crate::modules::game_room::RoomView;

    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<FurniLayer>().register::<WallItems>();
    });
    for name in ["game_furni", "game_furni_wall_items"] {
        engine.modules.load(&mut engine.state, name).unwrap();
    }
    engine.state.room = Some(RoomView::new(1, "model_test".into()));
    let feed = |engine: &mut Engine, name: &str, f: &dyn Fn(&mut Writer)| {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        engine.modules.packet(&mut engine.state, name, &out[6..]);
    };
    let lamp = |w: &mut Writer, place: &str| {
        w.str("8").int(1).str(place).str("0").int(-1).int(0).int(1);
    };
    let place = |engine: &Engine| match engine.state.furni.wall[&8].location {
        WallLocation::Spot(spot) => spot.to_location_string(),
        WallLocation::Old { .. } => String::new(),
    };
    feed(&mut engine, "ItemAdd", &|w| {
        lamp(w, ":w=3,2 l=6,58 l");
        w.str("Tester");
    });
    assert_eq!(place(&engine), ":w=3,2 l=6,58 l");
    feed(&mut engine, "ItemUpdate", &|w| lamp(w, ":w=7,0 l=14,-5 r"));
    assert_eq!(place(&engine), ":w=7,0 l=14,-5 r");
    let step = WiredWallItemMove {
        item_id: 8,
        direction_right: true,
        old_wall: (7, 0),
        old_offset: (14, -5),
        new_wall: (8, 0),
        new_offset: (2, 9),
        animation_time: 500,
    };
    let moves = WiredMovements { wall_item_moves: vec![step], ..WiredMovements::default() };
    feed(&mut engine, "WiredMovements", &|w| moves.write(w));
    let moved = WallSpot { wall_x: 8, wall_y: 0, local_x: 2, local_y: 9, right: true };
    assert_eq!(place(&engine), moved.to_location_string());
    assert_eq!(engine.state.room.as_ref().and_then(|room| room.spot_of(&WallLocation::Spot(moved))), Some(moved));
}

mod play_test {
    use assets::gamedata::base_class;
    use assets::library::Library;
    use proto::messages::{FloorObject, StuffData};
    use proto::wire::Writer;

    use super::super::{FurniLayer, actions};
    use crate::engine::Engine;
    use crate::engine::assets::Decoded;
    use crate::engine::pick::Target;
    use crate::host::{Ctx, Settings};
    use crate::modules::game_room::{Room, RoomView};
    use room::furni::SpriteTag;

    const OWNER_LEVEL: i32 = 4;
    const CONTROLLERS_USE: i32 = 1;
    const EVERYBODY_USES: i32 = 2;
    const LOCKED: Target = Target::Furni(7);
    const PUBLIC: Target = Target::Furni(8);

    fn testing_room() -> Engine {
        let mut engine = Engine::new(Settings::default(), |m| {
            m.register::<Room>().register::<FurniLayer>();
        });
        engine.modules.load(&mut engine.state, "game_furni").unwrap();
        let mut room = RoomView::new(1, "model_test".into());
        room.rights.granted_level = OWNER_LEVEL;
        engine.state.room = Some(room);
        for (id, usage_policy) in [(7, CONTROLLERS_USE), (8, EVERYBODY_USES)] {
            let object = FloorObject {
                id,
                type_id: 1,
                x: 3,
                y: 4,
                direction: 0,
                z: 0.0,
                size_z: 0.0,
                extra: 0,
                data: StuffData::default(),
                expiry: -1,
                usage_policy,
                owner_id: 1,
                owner_name: String::new(),
                static_class: None,
            };
            let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_furni" };
            FurniLayer::add(&mut ctx, object);
        }
        engine.state.preferences.wired.play_test = true;
        engine
    }

    fn sent(engine: &mut Engine, act: impl FnOnce(&mut Ctx)) -> Vec<&'static str> {
        act(&mut Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_furni" });
        let mut names = Vec::new();
        engine.modules.bus.outbox.drain(|name, _| names.push(name));
        names
    }

    #[test]
    fn nothing_is_moved_or_picked_up_while_play_testing() {
        let mut engine = testing_room();
        assert_eq!(engine.state.controller_level(), 0);
        assert!(!actions::can_manipulate(&engine.state, LOCKED));
        assert!(sent(&mut engine, |ctx| actions::pickup(ctx, LOCKED)).is_empty());
        sent(&mut engine, |ctx| actions::start_move(ctx, LOCKED));
        assert!(engine.state.placing.is_none());
        engine.state.preferences.wired.play_test = false;
        assert_eq!(engine.state.controller_level(), OWNER_LEVEL);
        assert!(actions::can_manipulate(&engine.state, LOCKED));
        assert_eq!(sent(&mut engine, |ctx| actions::pickup(ctx, LOCKED)), ["PickupObject"]);
    }

    #[test]
    fn only_furni_everybody_may_use_change_while_play_testing() {
        let mut engine = testing_room();
        assert!(sent(&mut engine, |ctx| actions::use_object(ctx, LOCKED)).is_empty());
        assert_eq!(sent(&mut engine, |ctx| actions::use_object(ctx, PUBLIC)), ["UseFurniture"]);
    }

    #[test]
    fn the_use_button_does_the_same_as_a_double_click() {
        for (logic, message) in [("furniture_one_way_door", "EnterOneWayDoor"), ("furniture_randomstate", "SetRandomState")] {
            let mut engine = testing_room();
            engine.state.preferences.wired.play_test = false;
            let class = engine.state.furni.floor[&7].class.clone();
            let json = format!(r#"{{"name":"{class}","logicType":"{logic}","visualizationType":"furniture_static"}}"#);
            let library = Library::from_parts(&class, json.as_bytes(), None).expect("a library");
            engine.state.assets.adopt(base_class(&class), Decoded::Library(Box::new(library), None, None));
            let Some(mut renderer) = render::headless() else { return };
            engine.state.assets.pump(&mut renderer);
            assert_eq!(sent(&mut engine, |ctx| actions::use_object(ctx, LOCKED)), [message]);
            assert_eq!(sent(&mut engine, |ctx| actions::double_click(ctx, LOCKED, SpriteTag::Plain)), [message]);
        }
    }

    #[test]
    fn rooms_with_free_movements_ignore_the_play_test() {
        let mut engine = testing_room();
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.bool(false).bool(false).bool(true);
        w.finish();
        engine.modules.load(&mut engine.state, "game_room").unwrap();
        engine.modules.packet(&mut engine.state, "ConfigurationItemStates", &out[6..]);
        assert_eq!(engine.state.controller_level(), 0);
        assert!(actions::can_manipulate(&engine.state, LOCKED));
        assert_eq!(sent(&mut engine, |ctx| actions::pickup(ctx, LOCKED)), ["PickupObject"]);
        assert_eq!(sent(&mut engine, |ctx| actions::use_object(ctx, LOCKED)), ["UseFurniture"]);
    }
}

mod moves {
    use assets::furni::{FurniModel, Visualization};
    use glam::DVec3;
    use proto::messages::HeightMap;

    use super::super::moving::{FurniMove, Pointed, Reach};
    use crate::modules::game_room::RoomView;

    const FLAT: i16 = 0;
    const RAISED: i16 = 256;
    const BLOCKED: i16 = 0x4000;
    const VOID: i16 = -1;

    fn at(tile: (i32, i32)) -> Pointed {
        Pointed { hover: Some(tile), ..Pointed::default() }
    }

    fn view(rows: &[&[i16]]) -> RoomView {
        let mut view = RoomView::new(1, "model_test".into());
        view.set_stack(HeightMap { width: rows[0].len() as i32, heights: rows.iter().flat_map(|r| r.iter().copied()).collect() });
        view
    }

    fn model(x: f32, y: f32, directions: &[u16], logic: &str) -> FurniModel {
        FurniModel {
            logic_type: logic.into(),
            visualization: Visualization::Static,
            dimensions: [x, y, 1.0],
            center_z: 0.5,
            directions: directions.to_vec(),
            sizes: Vec::new(),
            sound_sample: None,
            credits: None,
            action: None,
            particle_systems: Vec::new(),
            planets: Vec::new(),
            plane_mask: None,
            custom_variables: Vec::new(),
        }
    }

    #[test]
    fn free_tiles_at_the_same_height_take_the_object() {
        let view = super::moves::view(&[&[FLAT, FLAT, FLAT], &[FLAT, FLAT, FLAT]]);
        let m = FurniMove::start(5, DVec3::new(0.0, 0.0, 0.0), 0, &model(1.0, 1.0, &[0, 90], ""));
        let t = m.target(&view, Some((2, 1)));
        assert!(t.valid);
        assert_eq!((t.location, t.direction), (DVec3::new(2.0, 1.0, 0.0), 0));
    }

    #[test]
    fn blocked_or_uneven_tiles_fall_back_to_the_origin() {
        let view = view(&[&[FLAT, FLAT, BLOCKED], &[FLAT, VOID, RAISED]]);
        let m = FurniMove::start(5, DVec3::new(0.0, 0.0, 0.0), 0, &model(2.0, 1.0, &[0, 90], ""));
        for tile in [Some((1, 0)), Some((1, 1)), None] {
            let t = m.target(&view, tile);
            assert!(!t.valid, "{tile:?}");
            assert_eq!(t.location, DVec3::ZERO);
        }
    }

    #[test]
    fn the_own_footprint_never_blocks_and_rotation_is_tried_next() {
        let view = view(&[&[RAISED, RAISED, FLAT], &[FLAT, FLAT, FLAT], &[FLAT, FLAT, FLAT]]);
        let m = FurniMove::start(5, DVec3::new(0.0, 0.0, 1.0), 0, &model(2.0, 1.0, &[90, 0], ""));
        let t = m.target(&view, Some((1, 0)));
        assert!(!t.valid);
        let view = super::moves::view(&[&[FLAT, FLAT, FLAT], &[FLAT, FLAT, FLAT]]);
        let m = FurniMove::start(5, DVec3::new(0.0, 0.0, 0.0), 0, &model(2.0, 1.0, &[0, 90], ""));
        let t = m.target(&view, Some((2, 0)));
        assert!(t.valid);
        assert_eq!(t.direction, 90);
    }

    #[test]
    fn custom_stack_height_ignores_heights_and_blocking() {
        let view = view(&[&[FLAT, BLOCKED, RAISED]]);
        let m = FurniMove::start(5, DVec3::ZERO, 0, &model(1.0, 1.0, &[0], "furniture_custom_stack_height"));
        let t = m.target(&view, Some((2, 0)));
        assert!(t.valid);
        assert_eq!(t.location.z, 1.0);
    }

    #[test]
    fn moving_onto_a_stack_of_equal_height_lifts_the_object() {
        let view = view(&[&[FLAT, RAISED, RAISED], &[FLAT, RAISED, RAISED]]);
        let mut m = FurniMove::start(5, DVec3::ZERO, 0, &model(2.0, 2.0, &[0, 90], ""));
        let t = m.target(&view, Some((1, 0)));
        assert!(t.valid);
        assert_eq!(t.location, DVec3::new(1.0, 0.0, 1.0));
        m.apply(at((1, 0)), t);
        assert!(!m.needs_update(at((1, 0))));
        assert!(m.needs_update(at((2, 0))));
        assert!(m.needs_update(Pointed { heights: 1, ..at((1, 0)) }), "something was left there");
        assert_eq!((m.location, m.direction, m.valid), (DVec3::new(1.0, 0.0, 1.0), 0, true));
    }

    #[test]
    fn rotating_the_preview_keeps_it_in_place_and_becomes_the_new_origin() {
        let view = view(&[&[FLAT, FLAT, FLAT], &[FLAT, FLAT, FLAT], &[FLAT, FLAT, FLAT]]);
        let mut m = FurniMove::start(5, DVec3::ZERO, 0, &model(2.0, 1.0, &[0, 90, 180, 270], ""));
        let t = m.target(&view, Some((1, 1)));
        m.apply(at((1, 1)), t);
        assert!(m.rotate(&view, true));
        assert_eq!((m.direction, m.origin, m.origin_direction), (90, DVec3::new(1.0, 1.0, 0.0), 90));
        assert!(m.needs_update(at((1, 1))));
        let t = m.target(&view, Some((1, 1)));
        assert_eq!((t.location, t.direction, t.valid), (DVec3::new(1.0, 1.0, 0.0), 90, true));
        assert!(m.rotate(&view, false));
        assert_eq!(m.direction, 0);
    }

    #[test]
    fn what_reaches_any_tile_is_shown_where_it_does_not_fit_and_only_out_of_the_room_is_refused() {
        let view = view(&[&[FLAT, BLOCKED, FLAT], &[FLAT, RAISED, VOID]]);
        let mut p = FurniMove::place(77, 0, &model(1.0, 1.0, &[0, 90], ""));
        let blocked = Pointed { reach: Reach::Anywhere, ..at((1, 0)) };
        assert!(!p.target_within(&view, blocked.hover, Reach::WhereItFits).valid);
        let shown = p.target_within(&view, blocked.hover, blocked.reach);
        assert_eq!((shown.valid, shown.fits), (true, false));
        p.apply(blocked, shown);
        assert!(p.rotate(&view, true) && p.needs_update(blocked));
        let turned = p.target_within(&view, blocked.hover, blocked.reach);
        assert_eq!((turned.direction, turned.valid, turned.fits), (90, true, false), "turning it does not make it fit");
        assert!(p.target_within(&view, Some((1, 1)), Reach::Anywhere).fits);
        assert!(!p.target_within(&view, Some((2, 1)), Reach::Anywhere).valid);
        let wide = FurniMove::place(78, 0, &model(2.0, 1.0, &[0], ""));
        assert!(!wide.target_within(&view, Some((1, 1)), Reach::Anywhere).valid, "half of it is out of the room");
    }

    #[test]
    fn rotating_into_a_blocked_footprint_is_refused() {
        let view = view(&[&[FLAT, FLAT], &[BLOCKED, FLAT]]);
        let mut m = FurniMove::start(5, DVec3::ZERO, 0, &model(2.0, 1.0, &[0, 90], ""));
        assert!(!m.rotate(&view, true));
        assert_eq!(m.direction, 0);
    }

    #[test]
    fn placing_starts_off_the_map_with_the_first_allowed_direction() {
        let view = view(&[&[VOID, FLAT, FLAT], &[FLAT, FLAT, BLOCKED]]);
        let p = FurniMove::place(77, 0, &model(1.0, 1.0, &[90, 180], ""));
        assert_eq!((p.origin, p.direction), (super::super::moving::PLACEMENT_ORIGIN, 90));
        assert!(p.target(&view, Some((1, 0))).valid);
        assert!(!p.target(&view, Some((2, 1))).valid);
        assert!(!p.target(&view, None).valid);
        assert_eq!(FurniMove::place(77, 180, &model(1.0, 1.0, &[90, 180], "")).direction, 180);
    }
}

mod pushable {
    use glam::DVec3;
    use proto::wire::Writer;

    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::game_room::Room;

    use super::FurniLayer;

    const BALL: i32 = 7;

    fn send(engine: &mut Engine, name: &str, x: i32, y: i32, state: &str) {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(BALL).int(1).int(x).int(y).int(0).str("0").str("0").int(0).int(0).str(state).int(-1).int(2).int(1);
        if name == "ObjectAdd" {
            w.str("Tester");
        }
        w.finish();
        engine.modules.packet(&mut engine.state, name, &out[6..]);
    }

    #[test]
    fn a_kicked_ball_rolls_at_the_speed_its_state_carries() {
        let mut engine = Engine::new(Settings::default(), |m| {
            m.register::<Room>().register::<FurniLayer>();
        });
        engine.modules.load(&mut engine.state, "game_furni").unwrap();
        send(&mut engine, "ObjectAdd", 3, 3, "0");
        engine.state.furni.floor.get_mut(&BALL).unwrap().pushable = true;
        send(&mut engine, "ObjectUpdate", 4, 3, "55");
        let ball = &mut engine.state.furni.floor.get_mut(&BALL).unwrap().motion;
        assert_eq!(ball.position(), DVec3::new(3.0, 3.0, 0.0));
        ball.update(40);
        assert!((ball.position().x - 3.4).abs() < 1e-9);
        ball.update(100);
        assert_eq!(ball.position(), DVec3::new(4.0, 3.0, 0.0));
        assert!(!ball.is_moving());
    }
}

#[test]
fn recolor_updates_write_the_channels_into_the_furni_data() {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<FurniLayer>();
    });
    engine.modules.load(&mut engine.state, "game_furni").unwrap();
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    w.int(4).int(1).int(2).int(2).int(0).str("0").str("0").int(0).int(0).str("1").int(-1).int(2).int(1).str("Tester");
    w.finish();
    engine.modules.packet(&mut engine.state, "ObjectAdd", &out[6..]);
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    w.int(1).int(2).int(4).int(99).short(12).short(34).short(56);
    w.finish();
    engine.modules.packet(&mut engine.state, "FurniRecolorUpdate", &out[6..]);
    let data = &engine.state.furni.floor[&4].object.data;
    assert_eq!((data.state.as_str(), data.values.get("r"), data.values.get("g"), data.values.get("b")), ("1", Some("12"), Some("34"), Some("56")));
    assert!(!engine.state.furni.floor.contains_key(&99));
}
