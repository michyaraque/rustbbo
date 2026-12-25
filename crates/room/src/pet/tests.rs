use ahash::AHashMap;
use assets::furni::FurniModel;
use assets::library::{AssetFrame, Library};
use assets::palette::Palette;

use super::{PetObject, PetVisualization};

const MODEL: &str = r#"{"logicType":"pet","visualizationType":"pet_animated","visualizations":[{"size":64,"layerCount":2,"angle":45,
    "layers":{"0":{"tag":"body"},"1":{"tag":"head"}},
    "directions":{"2":{"layers":{"0":{"z":0},"1":{"z":10}}},"4":{"layers":{"0":{"z":0},"1":{"z":-20}}}},
    "postures":{"postures":[{"id":"std","animationId":0},{"id":"sit","animationId":1}]},
    "gestures":[{"id":"sml","animationId":5}],
    "animations":{"0":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":0}}}}},"1":{"frameSequences":{"0":{"frames":{"0":{"id":0}}}}}}},
                  "1":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":10,"offsets":{"0":{"direction":2,"x":3,"y":-4}}}}}}},
                                 "1":{"frameSequences":{"0":{"frames":{"0":{"id":10}}}}}}},
                  "5":{"layers":{"1":{"frameSequences":{"0":{"frames":{"0":{"id":50,"x":1}}}}}}}}}]}"#;

fn frame(x: u16, uses_palette: bool) -> AssetFrame {
    AssetFrame { x, y: 0, w: 4, h: 4, reg_x: 2, reg_y: 3, flip_h: false, flip_v: false, uses_palette }
}

fn library() -> Library {
    let mut assets = AHashMap::new();
    for (name, x, palette) in [
        ("pet_64_a_2_0", 0, true),
        ("pet_64_a_2_10", 4, true),
        ("pet_64_b_2_0", 8, false),
        ("pet_64_b_2_10", 24, false),
        ("pet_64_b_4_50", 12, false),
        ("pet_64_b_4_50_7", 16, true),
        ("pet_64_sd_2_0", 20, false),
    ] {
        assets.insert(name.into(), frame(x, palette));
    }
    let palette = |id: &str| Palette {
        source: Box::default(),
        id: id.into(),
        colors: vec![0; 256].into_boxed_slice(),
        primary: 0,
        secondary: 0,
        breed: 0,
        color_tag: -1,
        tags: Vec::new(),
        master: false,
    };
    Library {
        name: "pet".into(),
        borrowed: Default::default(),
        margins: Default::default(),
        emissions: Default::default(),
        assets,
        sheet: None,
        furni: FurniModel::from_json(serde_json::from_str(MODEL).unwrap()),
        palettes: vec![palette("3"), palette("9")],
        animations: None,
    }
}

fn names(vis: &PetVisualization, lib: &Library) -> Vec<(String, Option<i32>)> {
    vis.sprites()
        .iter()
        .map(|s| {
            let name = lib.assets.iter().find(|(_, f)| **f == s.layer.frame).map(|(n, _)| n.to_string()).unwrap_or_default();
            (name, s.palette)
        })
        .collect()
}

#[test]
fn standing_pet_uses_its_palette_and_draws_a_shadow() {
    let lib = library();
    let pet = PetObject::new("0 3 ff0000", 90, false);
    let mut vis = PetVisualization::new(1);
    assert!(vis.update("pet", &lib, &pet, 64, 100.0));
    assert_eq!(names(&vis, &lib), vec![("pet_64_a_2_0".into(), Some(3)), ("pet_64_b_2_0".into(), None), ("pet_64_sd_2_0".into(), None)]);
    let body = vis.sprites()[0].layer;
    assert_eq!((body.x, body.y, body.color), (-2, -3, 0xFF0000));
    let shadow = vis.sprites()[2].layer;
    assert_eq!((shadow.alpha, shadow.color), (48, 0xFFFFFF));
}

#[test]
fn posture_and_gesture_animate_in_parallel_with_the_head_turned() {
    let lib = library();
    let mut pet = PetObject::new("0 3 ff0000 1 1 7 9", 90, false);
    pet.set_direction(90, 180);
    pet.set_posture("sit");
    pet.set_gesture("sml", 0.0);
    let mut vis = PetVisualization::new(2);
    vis.update("pet", &lib, &pet, 64, 100.0);
    assert_eq!(
        names(&vis, &lib),
        vec![("pet_64_a_2_10".into(), Some(3)), ("pet_64_b_4_50_7".into(), Some(9)), ("pet_64_sd_2_0".into(), None)]
    );
    let [body, head, _] = vis.sprites() else { panic!() };
    assert_eq!((body.layer.x, body.layer.y), (-2 + 3, -3 - 4));
    assert_eq!(head.layer.x, -2 + 1);
    assert!(head.layer.relative_depth > body.layer.relative_depth, "the head uses the z of its own direction");
    pet.set_posture("ded");
    vis.update("pet", &lib, &pet, 64, 200.0);
    assert_eq!(
        names(&vis, &lib),
        vec![("pet_64_a_2_0".into(), Some(3)), ("pet_64_sd_2_0".into(), None)],
        "dead pets drop their gesture and fall back to the default posture"
    );
}

#[test]
fn a_pet_that_was_told_no_posture_takes_the_default_one() {
    let model = MODEL.replace(r#""postures":{"postures""#, r#""postures":{"defaultPosture":"sit","postures""#);
    let lib = Library { furni: FurniModel::from_json(serde_json::from_str(&model).unwrap()), ..library() };
    let mut vis = PetVisualization::new(4);
    vis.update("pet", &lib, &PetObject::new("0 3 ff0000", 90, false), 64, 0.0);
    assert_eq!(names(&vis, &lib)[..2], [("pet_64_a_2_10".into(), Some(3)), ("pet_64_b_2_10".into(), None)]);
}

#[test]
fn head_only_hides_the_body_and_the_shadow() {
    let lib = library();
    let pet = PetObject::new("0 3 ff0000 head", 90, false);
    let mut vis = PetVisualization::new(3);
    vis.update("pet", &lib, &pet, 64, 100.0);
    assert_eq!(names(&vis, &lib), vec![("pet_64_b_2_0".into(), None)]);
}
