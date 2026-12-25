use ahash::AHashMap;
use assets::furni::FurniModel;
use assets::library::{AssetFrame, Library};
use proto::messages::StuffValues;

use super::{FurniState, FurniVisualization, footprint};

fn library(model: &str, names: &[&str]) -> Library {
    let mut assets = AHashMap::new();
    for (i, name) in names.iter().enumerate() {
        let frame = AssetFrame { x: i as u16 * 4, y: 0, w: 4, h: 4, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false };
        assets.insert((*name).into(), frame);
    }
    Library {
        name: "test".into(),
        borrowed: Default::default(),
        margins: Default::default(),
        emissions: Default::default(),
        assets,
        sheet: None,
        furni: FurniModel::from_json(serde_json::from_str(model).unwrap()),
        palettes: Vec::new(),
        animations: None,
    }
}

fn drawn(vis: &FurniVisualization, lib: &Library) -> Vec<(String, i32, u8)> {
    vis.layers()
        .iter()
        .map(|l| {
            let name = lib.assets.iter().find(|(_, f)| **f == l.frame).map(|(n, _)| n.to_string()).unwrap_or_default();
            (name, l.x, l.alpha)
        })
        .collect()
}

fn run(vis: &mut FurniVisualization, kind: &str, lib: &Library, steps: usize) -> Vec<Vec<(String, i32, u8)>> {
    (0..steps)
        .map(|i| {
            vis.update(kind, lib, 64, i as f64 * 41.0);
            drawn(vis, lib)
        })
        .collect()
}

#[test]
fn sideways_furni_swap_their_dimensions() {
    assert_eq!(footprint(2, 1, 0), (2, 1));
    assert_eq!(footprint(2, 1, 90), (1, 2));
    assert_eq!(footprint(2, 1, 270), (1, 2));
    assert_eq!(footprint(0, 0, 180), (1, 1));
}

const LAMP: &str = r#"{"logicType":"furniture_multistate","visualizationType":"furniture_animated","visualizations":[{"size":64,"layerCount":1,"angle":45,
    "directions":{"2":{}},
    "animations":{"1":{"layers":{"0":{"loopCount":0,"frameSequences":{"0":{"frames":{"0":{"id":0},"1":{"id":1,"offsets":{"0":{"direction":2,"x":3}}}}}}}}},
                  "2":{"transitionTo":1,"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":9}}}}}}}}}]}"#;

#[test]
fn animated_furni_play_transitions_then_loop_with_directional_offsets() {
    let lib = library(LAMP, &["lamp_64_a_2_0", "lamp_64_a_2_1", "lamp_64_a_2_9", "lamp_64_sd_2_0"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 5);
    vis.receive(0, StuffValues::Legacy);
    let first = run(&mut vis, "lamp", &lib, 1);
    assert_eq!(first[0], vec![("lamp_64_a_2_0".into(), 0, 255), ("lamp_64_sd_2_0".into(), 0, 48)]);
    vis.receive(1, StuffValues::Legacy);
    let seen: Vec<(String, i32)> = (1..6)
        .map(|i| {
            vis.update("lamp", &lib, 64, i as f64 * 41.0);
            let d = drawn(&vis, &lib);
            (d[0].0.clone(), d[0].1)
        })
        .collect();
    assert_eq!(seen[0], ("lamp_64_a_2_9".into(), 0), "the transition into state 1 plays first");
    assert!(seen[1..].contains(&("lamp_64_a_2_1".into(), 3)), "frame 1 carries its direction offset: {seen:?}");
    assert!(seen[1..].contains(&("lamp_64_a_2_0".into(), 0)), "{seen:?}");
}

const LINK: &str = r#"{"logicType":"furniture_internal_link","visualizationType":"furniture_animated","logic":{"action":{"link":"help/tour","startState":1}},
    "visualizations":[{"size":64,"layerCount":1,"angle":45,"directions":{"2":{}},
    "animations":{"0":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":0}}}}}}},
                  "1":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":1}}}}}}},
                  "2":{"transitionTo":1,"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":9}}}}}}}}}]}"#;

#[test]
fn link_furni_light_up_after_a_while_and_calm_down_when_used() {
    let lib = library(LINK, &["link_64_a_2_0", "link_64_a_2_1", "link_64_a_2_9"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 5);
    vis.receive(0, StuffValues::Legacy);
    let mut frames = (0..40).map(|i| {
        vis.update("link", &lib, 64, i as f64 * 41.0);
        drawn(&vis, &lib)[0].0.clone()
    });
    assert!(frames.by_ref().take(19).all(|name| name == "link_64_a_2_0"));
    assert_eq!(frames.last().as_deref(), Some("link_64_a_2_1"));
    vis.show_state(0);
    vis.update("link", &lib, 64, 41.0 * 41.0);
    assert_eq!(drawn(&vis, &lib)[0].0, "link_64_a_2_0");
}

#[test]
fn a_furni_shown_in_another_state_goes_back_to_the_last_one_of_the_hotel() {
    let lib = library(LINK, &["link_64_a_2_0", "link_64_a_2_1", "link_64_a_2_9"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 5);
    let settled = |vis: &mut FurniVisualization, from: i32| {
        for frame in from..from + 5 {
            vis.update("link", &lib, 64, f64::from(frame) * 41.0);
        }
        drawn(vis, &lib)[0].0.clone()
    };
    vis.receive(0, StuffValues::Legacy);
    vis.show_state(0);
    assert_eq!(settled(&mut vis, 0), "link_64_a_2_0");
    vis.pretend_state(Some(1));
    assert_eq!(settled(&mut vis, 5), "link_64_a_2_1");
    vis.receive(0, StuffValues::Legacy);
    assert_eq!(settled(&mut vis, 10), "link_64_a_2_1", "what the hotel says waits under it");
    vis.pretend_state(None);
    vis.update("link", &lib, 64, 15.0 * 41.0);
    assert_eq!(drawn(&vis, &lib)[0].0, "link_64_a_2_0");
}

#[test]
fn rentable_spaces_tell_the_viewer_from_other_renters() {
    use super::rental_state;

    let rented = |renter: &str| StuffValues::Map(vec![("renterId".into(), renter.into())]);
    assert_eq!(rental_state(&StuffValues::Map(Vec::new()), 7), 0);
    assert_eq!((rental_state(&rented("8"), 7), rental_state(&rented("7"), 7)), (1, 2));
}

const CLOCK: &str = r#"{"logicType":"furniture_counter_clock","visualizationType":"furniture_counter_clock","visualizations":[{"size":64,"layerCount":3,"angle":45,
    "layers":{"0":{"tag":"seconds_sprite"},"1":{"tag":"ten_seconds_sprite"},"2":{"tag":"minutes_sprite"}},"directions":{"2":{}}}]}"#;

#[test]
fn counter_clocks_show_the_state_as_minutes_and_seconds() {
    let names: Vec<String> = (0..10).flat_map(|d| ["a", "b", "c"].map(|l| format!("clock_64_{l}_2_{d}"))).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let lib = library(CLOCK, &refs);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive(125, StuffValues::Legacy);
    vis.update("clock", &lib, 64, 0.0);
    let shown: Vec<String> = drawn(&vis, &lib).into_iter().map(|d| d.0).collect();
    assert_eq!(shown, vec!["clock_64_a_2_5", "clock_64_b_2_0", "clock_64_c_2_2"]);
}

const SCORE: &str = r#"{"logicType":"furniture_score","visualizationType":"furniture_score_board","visualizations":[{"size":64,"layerCount":2,"angle":45,
    "layers":{"0":{"tag":"ones_sprite"},"1":{"tag":"tens_sprite"}},"directions":{"2":{}}}]}"#;

#[test]
fn score_boards_count_towards_the_new_score() {
    let names: Vec<String> = (0..10).flat_map(|d| ["a", "b"].map(|l| format!("score_64_{l}_2_{d}"))).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let lib = library(SCORE, &refs);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive(12, StuffValues::Legacy);
    vis.update("score", &lib, 64, 1000.0);
    assert_eq!(vis.look().state, 0);
    vis.update("score", &lib, 64, 1100.0);
    assert_eq!(vis.look().state, 2, "two 50 ms steps passed");
    vis.update("score", &lib, 64, 2000.0);
    assert_eq!(vis.look().state, 12);
    let shown: Vec<String> = drawn(&vis, &lib).into_iter().map(|d| d.0).collect();
    assert_eq!(shown, vec!["score_64_a_2_2", "score_64_b_2_1"]);
}

const VOTES: &str = r#"{"logicType":"furniture_vote_counter","visualizationType":"furniture_vote_counter","visualizations":[{"size":64,"layerCount":1,"angle":45,
    "layers":{"0":{"tag":"ones_sprite"}},"directions":{"2":{}}}]}"#;

#[test]
fn vote_counters_hide_their_digits_for_minus_one() {
    let lib = library(VOTES, &["votes_64_a_2_0", "votes_64_a_2_7"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive(0, StuffValues::VoteResult(7));
    vis.update("votes", &lib, 64, 0.0);
    assert_eq!(drawn(&vis, &lib), vec![("votes_64_a_2_7".into(), 0, 255)]);
    let mut hidden = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    hidden.receive(0, StuffValues::VoteResult(-1));
    hidden.update("votes", &lib, 64, 0.0);
    assert_eq!(hidden.layers().len(), 0, "digit -1 has no asset, the reference hides it anyway");
}

const BOTTLE: &str = r#"{"logicType":"furniture_bottle","visualizationType":"furniture_bottle","visualizations":[{"size":64,"layerCount":1,"angle":45,"directions":{"2":{}},
    "animations":{"-1":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":100}}}}}}},
                  "3":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":3}}}}}}},
                  "12":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":12}}}}}}},
                  "20":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":20}}}}}}}}}]}"#;

#[test]
fn bottles_spin_then_slow_down_to_the_result() {
    let lib = library(BOTTLE, &["bottle_64_a_2_0", "bottle_64_a_2_3", "bottle_64_a_2_12", "bottle_64_a_2_20"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive(0, StuffValues::Legacy);
    let mut time = 0.0;
    let mut step = |vis: &mut FurniVisualization| {
        vis.update("bottle", &lib, 64, time);
        time += 41.0;
        drawn(vis, &lib).first().map(|d| d.0.clone()).unwrap_or_default()
    };
    assert_eq!(step(&mut vis), "bottle_64_a_2_0");
    vis.receive(-1, StuffValues::Legacy);
    step(&mut vis);
    vis.receive(3, StuffValues::Legacy);
    let seen: Vec<String> = (0..6).map(|_| step(&mut vis)).collect();
    let order: Vec<&str> =
        ["bottle_64_a_2_20", "bottle_64_a_2_12", "bottle_64_a_2_3"].into_iter().filter(|n| seen.iter().any(|s| s == n)).collect();
    assert_eq!(order, vec!["bottle_64_a_2_20", "bottle_64_a_2_12", "bottle_64_a_2_3"], "{seen:?}");
    let first = |n: &str| seen.iter().position(|s| s == n).unwrap();
    assert!(first("bottle_64_a_2_20") < first("bottle_64_a_2_12") && first("bottle_64_a_2_12") < first("bottle_64_a_2_3"));
}

const INVISIBLE: &str = r#"{"logicType":"furniture_basic","visualizationType":"furniture_static","visualizations":[{"size":64,"layerCount":2,"angle":45,
    "layers":{"1":{"tag":"invisible"}},"directions":{"2":{}}}]}"#;

#[test]
fn invisible_layers_vanish_when_the_room_hides_them() {
    let lib = library(INVISIBLE, &["box_64_a_2_0", "box_64_b_2_0"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.update("box", &lib, 64, 0.0);
    assert_eq!(vis.layers()[1].alpha, 255);
    vis.set_invisible_hidden(true);
    vis.update("box", &lib, 64, 41.0);
    assert_eq!((vis.layers()[1].alpha, vis.layers()[1].ignore_mouse), (0, true));
}

const STICKIE: &str = r#"{"logicType":"furniture_stickie","visualizationType":"furniture_stickie","visualizations":[{"size":64,"layerCount":1,"angle":45,
    "directions":{"2":{}},"colors":{"1":{"layers":{"0":{"color":10276607}}},"4":{"layers":{"0":{"color":16776243}}}}}]}"#;

const GUILD: &str = r#"{"logicType":"furniture_guild_customized","visualizationType":"furniture_guild_customized","visualizations":[{"size":64,"layerCount":4,"angle":45,
    "directions":{"2":{}},"layers":{"1":{"tag":"COLOR1"},"2":{"tag":"COLOR2"},"3":{"tag":"BADGE"}}}]}"#;

const GUILD_ICON: &str = r#"{"logicType":"furniture_guild_customized","visualizationType":"furniture_guild_customized","visualizations":[{"size":1,"layerCount":2,"angle":45,
    "directions":{"0":{}},"layers":{"0":{"tag":"COLOR1"},"1":{"tag":"COLOR2"}}}]}"#;

#[test]
fn guild_icons_take_their_colors_from_the_group() {
    let lib = library(GUILD_ICON, &["flag_icon_a", "flag_icon_b"]);
    let mut visualizer = super::Visualizer::default();
    let mut layers = Vec::new();
    let guild = super::GuildData::from_values(&StuffValues::Strings(vec![
        "0".into(),
        "7".into(),
        "b01014s01024".into(),
        "FFD601".into(),
        "E8E8E8".into(),
    ]));
    visualizer.icon_layers_with("flag", &lib, 0, Some(&guild), &mut layers);
    assert_eq!(layers.len(), 2);
    assert_eq!((layers[0].color, layers[1].color), (0xFFD601, 0xE8E8E8));
}

#[test]
fn guild_furni_take_their_colors_and_badge_from_their_stuff_data() {
    let lib = library(
        GUILD,
        &["flag_64_a_2_0", "flag_64_b_2_0", "flag_64_c_2_0", "flag_64_d_2_0", "flag_64_sd_2_0"],
    );
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive(0, StuffValues::Strings(vec!["0".into(), "7".into(), "b01014s01024".into(), "FFD601".into(), "E8E8E8".into()]));
    vis.set_guild_badge_image(Some((39, 39)));
    vis.update("flag", &lib, 64, 0.0);
    let layers = vis.layers();
    assert_eq!((layers[1].color, layers[2].color), (0xFFD601, 0xE8E8E8));
    assert_eq!((layers[3].external, layers[3].frame.w, layers[3].frame.h), (true, 39, 39));
    assert_eq!(layers[3].tag, super::SpriteTag::Badge);
    let mut defaults = FurniVisualization::new(FurniState::new(90, 0, 0), 2);
    defaults.update("flag", &lib, 64, 0.0);
    assert_eq!((defaults.layers()[1].color, defaults.layers()[2].color), (0xEE_EE_EE, 0x4B_4B_4B));
    assert_eq!((defaults.layers()[3].external, defaults.layers()[3].frame.w), (true, 0));
}

#[test]
fn stickies_take_their_colour_from_the_item_data() {
    let lib = library(STICKIE, &["note_64_a_2_0"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 1);
    vis.receive_item("9CCEFF");
    vis.update("note", &lib, 64, 0.0);
    assert_eq!(vis.layers()[0].color, 10276607);
    vis.receive_item("not a colour");
    vis.update("note", &lib, 64, 41.0);
    assert_eq!(vis.layers()[0].color, 16776243);
}

const PRESENT: &str = r#"{"logicType":"furniture_present","visualizationType":"furniture_gift_wrapped_fireworks",
    "logic":{"particleSystems":[{"size":64,"canvasId":3,"offsetY":10,"emitters":[{"id":1,"spriteId":1,"maxNumParticles":4,"particlesPerFrame":4,"fuseTime":1,
        "simulation":{"force":300,"direction":-1,"gravity":30,"airFriction":0.2,"shape":"sphere","energy":150},
        "particles":[{"lifeTime":30,"fade":false,"frames":["gift_64_e_0_1"]}]}]}]},
    "visualizations":[{"size":64,"layerCount":4,"angle":45,"directions":{"0":{}},
        "animations":{"0":{"layers":{"0":{},"1":{},"2":{},"3":{}}},
                      "1":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":10}}}}},"1":{},"2":{},"3":{}}}}}]}"#;

#[test]
fn wrapped_presents_show_their_box_and_ribbon_until_they_burst() {
    let names = ["gift_64_a_0_3", "gift_64_b_0_3", "gift_64_c_0_7", "gift_64_d_0_0", "gift_64_a_0_10", "gift_64_b_0_0", "gift_64_c_0_0", "gift_64_e_0_1"];
    let lib = library(PRESENT, &names);
    let mut vis = FurniVisualization::new(FurniState::new(0, 0, 0), 5);
    vis.set_wrapping(Some(super::gift::wrapping(3007)));
    vis.receive(0, StuffValues::Legacy);
    let closed = run(&mut vis, "gift", &lib, 1);
    let shown = |drawn: &[(String, i32, u8)]| drawn.iter().map(|(name, ..)| name.clone()).collect::<Vec<_>>();
    assert_eq!(shown(&closed[0]), names[..4]);
    vis.receive(1, StuffValues::Legacy);
    let mut frames = (1..80).map(|step| {
        vis.update("gift", &lib, 64, f64::from(step) * 41.0);
        shown(&drawn(&vis, &lib))
    });
    let burst = frames.find(|names| names.iter().any(|name| name == "gift_64_e_0_1")).expect("the present bursts");
    assert!(burst.contains(&"gift_64_a_0_10".to_string()) && !burst.contains(&"gift_64_b_0_0".to_string()), "{burst:?}");
    let settled = frames.last().expect("the burst ends");
    assert!(!settled.contains(&"gift_64_e_0_1".to_string()), "{settled:?}");
}

const MANNEQUIN: &str = r#"{"logicType":"furniture_mannequin","visualizationType":"furniture_mannequin","visualizations":[{"size":64,"layerCount":2,"angle":45,
    "layers":{"1":{"tag":"avatar_image","x":7,"y":9,"z":100}},"directions":{"2":{},"4":{}}}]}"#;

#[test]
fn mannequins_stand_their_avatar_on_the_furni_and_keep_the_last_outfit() {
    let lib = library(MANNEQUIN, &["doll_64_a_2_0"]);
    let mut vis = FurniVisualization::new(FurniState::new(90, 0, 0), 5);
    let outfit = |figure: &str| StuffValues::Map(vec![("GENDER".into(), "M".into()), ("FIGURE".into(), figure.into())]);
    vis.receive(0, outfit(""));
    vis.set_avatar_image(Some((90, 130)));
    vis.update("doll", &lib, 64, 0.0);
    assert_eq!((vis.layers().len(), vis.outfit()), (1, None));
    vis.receive(0, outfit("lg-270-82"));
    vis.update("doll", &lib, 64, 41.0);
    let avatar = vis.layers()[1];
    assert_eq!((avatar.x, avatar.y, avatar.frame.w, avatar.external), (-45, -130, 90, true));
    vis.receive(0, outfit(""));
    vis.update("doll", &lib, 64, 82.0);
    assert_eq!(vis.outfit().map(|outfit| &*outfit.figure), Some("lg-270-82"));
    assert_eq!(super::view_direction(&lib, 64, 180), Some(4));
}
