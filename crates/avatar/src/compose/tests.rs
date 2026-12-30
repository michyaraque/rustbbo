use std::cell::RefCell;

use super::*;
use crate::effects::EffectAnimation;
use crate::figure::parse_figure;

const ACTIONS: &str = r#"<actions>
    <action id="Lay" state="lay" precedence="100" main="1" geometrytype="horizontal" activepartset="figure" assetpartdefinition="lay"/>
    <action id="AvatarEffect" state="fx" precedence="220" geometrytype="vertical" animation="1" assetpartdefinition="std" prevents="dance"/>
    <action id="Dance" state="dance" precedence="230" geometrytype="vertical" activepartset="figure" animation="1" assetpartdefinition="std"/>
    <action id="CarryItem" state="cri" precedence="205" geometrytype="vertical" activepartset="handRight" assetpartdefinition="crr"><param id="default" value="1"/></action>
    <action id="Wave" state="wave" precedence="205" geometrytype="vertical" activepartset="handLeft" assetpartdefinition="wav"/>
    <action id="Sign" state="sign" precedence="210" geometrytype="vertical" activepartset="handLeft" assetpartdefinition="sig" prevents="dance"/>
    <action id="Move" state="mv" precedence="600" geometrytype="vertical" activepartset="walk" assetpartdefinition="wlk"/>
    <action id="Default" precedence="1000" state="std" main="1" isdefault="1" geometrytype="vertical" activepartset="figure" assetpartdefinition="std"/></actions>"#;

const FIGURE_DATA: &str = r#"<figuredata><colors>
        <palette id="1"><color id="1">FFCB98</color><color id="42">333333</color><color id="7">AA0000</color></palette></colors><sets>
        <settype type="hd" paletteid="1">
            <set id="180"><part type="hd" id="1" colorindex="1"/><part type="bd" id="1" colorindex="1"/><part type="lh" id="1" colorindex="1"/><part type="rh" id="1" colorindex="1"/></set></settype>
        <settype type="hr" paletteid="1">
            <set id="115"><part type="hr" id="115" colorindex="1"/></set></settype>
        <settype type="cc" paletteid="1">
            <set id="900"><part type="cc" id="901" colorindex="1"/><part type="lc" id="902" colorindex="1"/><part type="rc" id="902" colorindex="1"/><part type="lc" id="903" colorindex="2"/><part type="rc" id="903" colorindex="2"/><hiddenlayers><layer parttype="ls"/></hiddenlayers></set></settype></sets></figuredata>"#;

const MAP: &str = r#"<map><lib id="hh_human_body" revision="1"><part id="1" type="bd"/><part id="1" type="hd"/><part id="1" type="lh"/><part id="1" type="rh"/></lib>
    <lib id="hair" revision="2"><part id="115" type="hr"/></lib>
    <lib id="robe_f" revision="3"><part id="901" type="cc"/></lib>
    <lib id="robe_m" revision="3"><part id="902" type="lc"/><part id="902" type="rc"/></lib></map>"#;

struct Fake(&'static [(&'static str, &'static str)]);

impl AssetSource for Fake {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        self.0.iter().any(|(l, a)| *l == library && *a == asset).then_some(AssetFrame {
            x: 0,
            y: 0,
            w: 20,
            h: 30,
            reg_x: -22,
            reg_y: 50,
            flip_h: false,
            flip_v: false,
            uses_palette: false,
        })
    }
}

struct Linked<'a>(&'a Fake);

impl AssetSource for Linked<'_> {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        self.0.frame(library, asset).map(|frame| AssetFrame { flip_h: true, ..frame })
    }
}

#[derive(Default)]
struct Recorder(RefCell<Vec<String>>);

impl AssetSource for Recorder {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        self.0.borrow_mut().push(format!("{library}/{asset}"));
        None
    }
}

struct World {
    data: FigureData,
    map: FigureMap,
    animations: Animations,
    actions: Actions,
    geometry: AvatarGeometry,
    effects: Effects,
    effect_map: EffectMap,
}

impl World {
    fn new() -> Self {
        let mut map = FigureMap::parse(MAP).unwrap();
        let effect_map =
            EffectMap::parse(r#"<map><effect id="5" lib="Torch" type="fx"/><effect id="2" lib="Hoverboard" type="fx"/></map>"#, &mut map)
                .unwrap();
        let mut actions = Actions::parse(ACTIONS, include_str!("../../tests/partsets.xml")).unwrap();
        actions.add_offsets("lay", include_str!("../../tests/action_offset_lay.xml")).unwrap();
        let mut effects = Effects::default();
        effects.register(
            EffectAnimation::parse(
                r#"{"animations":{"Torch":{"name":"fx.5","adds":[{"id":"ri","align":"rightitem","base":"fx5_1"}],
                "sprites":[{"id":"fx5_2","member":"std_fx5_2_1","ink":33,"directionList":[{"id":2,"dx":-18,"dy":11,"dz":1}]}],
                "frames":[{"fxs":[{"id":"fx5_2","frame":0,"action":"Default"}],"bodyparts":[{"id":"rightarm","frame":0,"action":"CarryItem"},{"id":"rightitem","frame":0,"base":"fx5_1","action":"CarryItem"}]}]}}}"#,
            )
            .unwrap()
            .unwrap(),
        );
        effects.register(
            EffectAnimation::parse(
                r#"{"animations":{"Hoverboard":{"name":"fx.2","directions":[{"offset":2}],"sprites":[{"id":"avatar"}],"frames":[{"fxs":[{"id":"avatar","frame":0,"dy":-20}]}]}}}"#,
            )
            .unwrap()
            .unwrap(),
        );
        Self {
            data: FigureData::parse(FIGURE_DATA).unwrap(),
            map,
            animations: Animations::parse(include_str!("../../tests/animation.xml")).unwrap(),
            actions,
            geometry: AvatarGeometry::parse(include_str!("../../tests/geometry.xml")).unwrap(),
            effects,
            effect_map,
        }
    }

    fn inputs(&self) -> Inputs<'_> {
        Inputs {
            data: &self.data,
            map: &self.map,
            animations: &self.animations,
            actions: &self.actions,
            geometry: &self.geometry,
            effects: &self.effects,
            effect_map: &self.effect_map,
        }
    }
}

const BODY_ASSETS: &[(&str, &str)] = &[
    ("hh_human_body", "h_std_bd_1_2_0"),
    ("hh_human_body", "h_std_hd_1_2_0"),
    ("hh_human_body", "h_std_lh_1_2_0"),
    ("hh_human_body", "h_std_rh_1_2_0"),
    ("hh_human_body", "h_std_bd_1_4_0"),
    ("hair", "h_std_hr_115_2_0"),
    ("robe_f", "h_std_cc_901_2_0"),
    ("robe_m", "h_std_lc_902_2_0"),
    ("robe_m", "h_std_lc_903_2_0"),
    ("Torch", "h_crr_ri_fx5_1_2_0"),
    ("Torch", "h_std_fx5_2_1_0_0"),
];

fn stand(body: u8) -> Pose {
    Pose { body, head: body, ..Pose::default() }
}

#[test]
fn composes_standing_figure_in_paint_order() {
    let world = World::new();
    let figure = parse_figure("hd-180-1.hr-115-42");
    let mut out = Vec::new();
    Composer::default().compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, stand(2), &mut out);
    let libs: Vec<&str> = out.iter().map(|p| world.map.name(p.library)).collect();
    assert_eq!(libs, vec!["hh_human_body", "hh_human_body", "hh_human_body", "hair", "hh_human_body"]);
    let bd = out[1];
    assert_eq!((bd.x, bd.y), (-32 + 22, -50));
    assert_eq!(bd.tint, Some(0xFFCB98));
    assert_eq!(out[3].tint, Some(0x333333));
}

#[test]
fn mirrors_west_facing_parts_around_the_body_part_union() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let mut out = Vec::new();
    Composer::default().compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, stand(4), &mut out);
    let bd = out.iter().find(|p| p.mirrored && p.frame.w == 20).unwrap();
    assert_eq!(bd.x, -45 + 13 + 67 - 22 - 20);
}

#[test]
fn finds_robe_sleeves_in_another_library_of_the_same_set() {
    let world = World::new();
    let figure = parse_figure("hd-180-1.cc-900-7-7");
    let mut out = Vec::new();
    Composer::default().compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, stand(2), &mut out);
    let libs: Vec<&str> = out.iter().map(|p| world.map.name(p.library)).collect();
    assert!(libs.contains(&"robe_f"));
    assert_eq!(libs.iter().filter(|l| **l == "robe_m").count(), 2, "both sleeve layers, including the unmapped 903");
}

#[test]
fn wave_moves_only_the_left_arm() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let rec = Recorder::default();
    let mut out = Vec::new();
    let pose = Pose { expression: Some(Expression::Wave), ..stand(2) };
    Composer::default().compose(&world.inputs(), &rec, &figure, pose, &mut out);
    let asked = rec.0.borrow();
    assert!(asked.iter().any(|a| a.ends_with("/h_wav_lh_1_2_0")));
    assert!(asked.iter().any(|a| a.ends_with("/h_std_rh_1_2_0")));
    assert!(!asked.iter().any(|a| a.contains("h_wav_rh") || a.contains("h_wav_bd")));
}

#[test]
fn sign_holds_the_card_of_its_type_in_the_left_hand() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let rec = Recorder::default();
    let mut out = Vec::new();
    let pose = Pose { sign: Some(14), ..stand(2) };
    Composer::default().compose(&world.inputs(), &rec, &figure, pose, &mut out);
    let asked = rec.0.borrow();
    assert!(asked.iter().any(|a| a.ends_with("/h_sig_li_14_2_0")));
    assert!(asked.iter().any(|a| a.ends_with("/h_sig_lh_1_2_0")));
}

#[test]
fn a_duplicate_action_is_requested_once() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let mut out = Vec::new();
    let mut composer = Composer::default();
    let pose = Pose { dance: Some(2), expression: Some(Expression::Jump), ..stand(2) };
    composer.compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, pose, &mut out);
    assert_eq!(composer.actions.iter().filter(|a| world.actions.def(a.action).state.as_ref() == "dance").count(), 1);
}

#[test]
fn torch_effect_adds_its_hand_item_and_sprite() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let mut composer = Composer::default();
    let mut out = Vec::new();
    let pose = Pose { effect: Some(EffectPose { id: 5, start: 0 }), ..stand(2) };
    composer.compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, pose, &mut out);
    assert!(out.iter().any(|p| world.map.name(p.library) == "Torch"), "ri drawn from the effect library with the layer base");
    let sprite = composer.sprites()[0];
    assert_eq!(world.map.name(sprite.library), "Torch");
    assert_eq!((sprite.x, sprite.y, sprite.additive), (22 - 32 - 18, -50 + 11, true));
    assert!((sprite.depth + 0.013).abs() < 1e-9);
}

#[test]
fn a_picture_linked_as_its_mirror_is_drawn_as_it_is() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let pose = Pose { effect: Some(EffectPose { id: 5, start: 0 }), ..stand(2) };
    let places = |source: &dyn Fn(&mut Composer, &mut Vec<Placed>)| {
        let (mut composer, mut out) = (Composer::default(), Vec::new());
        source(&mut composer, &mut out);
        let parts: Vec<_> = out.iter().map(|part| (part.x, part.y, part.mirrored, part.picture)).collect();
        (parts, composer.sprites().iter().map(|sprite| (sprite.x, sprite.y)).collect::<Vec<_>>())
    };
    let own = places(&|composer, out| composer.compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, pose, out));
    let linked = places(&|composer, out| composer.compose(&world.inputs(), &Linked(&Fake(BODY_ASSETS)), &figure, pose, out));
    assert!(!own.0.is_empty() && !own.1.is_empty());
    assert_eq!(own, linked);
}

#[test]
fn hoverboard_turns_the_body_and_lifts_the_avatar() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let rec = Recorder::default();
    let mut composer = Composer::default();
    let mut out = Vec::new();
    let pose = Pose { effect: Some(EffectPose { id: 2, start: 0 }), ..stand(0) };
    composer.compose(&world.inputs(), &rec, &figure, pose, &mut out);
    assert_eq!(composer.avatar_shift(), (0, -20));
    assert!(rec.0.borrow().iter().any(|a| a.ends_with("/h_std_bd_1_2_0")));
}

#[test]
fn lay_uses_the_action_canvas_offsets() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let mut composer = Composer::default();
    let mut out = Vec::new();
    let pose = Pose { posture: Posture::Lay, ..stand(2) };
    composer.compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, pose, &mut out);
    let c = composer.canvas();
    assert_eq!((c.x, c.y, c.width, c.height), (-32 + 22 - 32, -80 + 16 + 17 + 32, 128, 80));
}

#[test]
fn a_walking_avatar_keeps_its_dance() {
    let world = World::new();
    let figure = parse_figure("hd-180-1");
    let mut out = Vec::new();
    let mut composer = Composer::default();
    let pose = Pose { posture: Posture::Walk, dance: Some(1), ..stand(2) };
    composer.compose(&world.inputs(), &Fake(BODY_ASSETS), &figure, pose, &mut out);
    assert!(composer.actions.iter().any(|a| world.actions.def(a.action).state.as_ref() == "dance"));
}

#[test]
fn parts_are_cut_at_the_edges_of_the_avatar_canvas() {
    let canvas = CanvasRect { x: -45, y: -114, width: 90, height: 130 };
    let part = |x: i32, y: i32, mirrored: bool| Placed {
        kind: PartKind::default(),
        library: LibraryId::default(),
        frame: AssetFrame { x: 100, y: 200, w: 20, h: 30, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false },
        x,
        y,
        mirrored,
        tint: None,
        alpha: 255,
        picture: (0, 0),
    };
    let cut = |p: Placed| p.clipped(canvas).map(|c| (c.x, c.y, c.frame.x, c.frame.y, c.frame.w, c.frame.h));
    assert_eq!(cut(part(-10, -50, false)), Some((-10, -50, 100, 200, 20, 30)));
    assert_eq!(cut(part(-50, -120, false)), Some((-45, -114, 105, 206, 15, 24)));
    assert_eq!(cut(part(-50, -50, true)), Some((-45, -50, 100, 200, 15, 30)));
    assert_eq!(cut(part(40, 0, true)), Some((40, 0, 115, 200, 5, 16)));
    assert_eq!(cut(part(110, -50, false)), None);
}

#[test]
fn effects_lift_the_face_by_their_average_head_and_figure_layers() {
    let mut world = World::new();
    let hop = r#"{"animations":{"Hop":{"name":"fx.7","sprites":[{"id":"avatar","directionList":[{"id":2,"dx":0,"dy":-4,"dz":0}]}],
        "frames":[{"repeats":3,"fxs":[{"id":"avatar","frame":0,"dy":-2}],"bodyparts":[{"id":"head","frame":0,"dy":-8,"action":"Default"}]},
        {"bodyparts":[{"id":"head","frame":0,"action":"Default"}]}]}}}"#;
    world.effects.register(EffectAnimation::parse(hop).unwrap().unwrap());
    let mut composer = Composer::default();
    let mut rise = |id: u16| composer.effect_rise(&world.inputs(), Pose { effect: Some(EffectPose { id: id.into(), start: 0 }), ..stand(2) });
    assert_eq!(rise(7), EffectRise { head: -6.0, figure: -5.5 });
    assert_eq!(rise(2), EffectRise { head: 0.0, figure: -20.0 });
    assert_eq!(rise(5), EffectRise::default());
    assert_eq!(composer.effect_rise(&world.inputs(), stand(2)), EffectRise::default());
}
