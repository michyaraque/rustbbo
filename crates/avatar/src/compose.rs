use std::fmt::Write;

use assets::library::AssetFrame;

use crate::actions::{ActionDef, Actions};
use crate::animation::Animations;
use crate::data::{BodyPart, Geometry, flipped_kind, items, keeps_direction_when_flipped, paint_order};
use crate::effects::{EffectAnimation, Override};
use crate::figure::{FigureData, FigureEntry, FigureMap, LibraryId};
use crate::kind;
use crate::kind::PartKind;

pub const SCALE: i32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Posture {
    #[default]
    Stand,
    Walk,
    Sit,
    Lay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    #[default]
    Large,
    Small,
}

impl Scale {
    pub fn prefix(self) -> &'static str {
        match self {
            Scale::Large => "h",
            Scale::Small => "sh",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Wave,
    Blow,
    Laugh,
    Respect,
    Sign,
    Idle,
    Talk,
    Smile,
    Sad,
    Angry,
    Surprised,
    Sleep,
    Carry,
    Use,
}

impl Gesture {
    pub fn from_expression(id: i32) -> Option<(Gesture, Option<u32>)> {
        match id {
            1 => Some((Gesture::Wave, Some(5000))),
            2 => Some((Gesture::Blow, Some(1400))),
            3 => Some((Gesture::Laugh, Some(2000))),
            5 => Some((Gesture::Idle, None)),
            7 => Some((Gesture::Respect, Some(2000))),
            _ => None,
        }
    }

    pub fn state(self) -> &'static str {
        match self {
            Gesture::Wave => "wave",
            Gesture::Blow => "blow",
            Gesture::Laugh => "laugh",
            Gesture::Respect => "respect",
            Gesture::Sign => "sign",
            Gesture::Idle => "idle",
            Gesture::Talk => "talk",
            Gesture::Smile => "sml",
            Gesture::Sad => "sad",
            Gesture::Angry => "agr",
            Gesture::Surprised => "srp",
            Gesture::Sleep => "Sleep",
            Gesture::Carry => "cri",
            Gesture::Use => "usei",
        }
    }
}

impl Posture {
    pub fn state(self) -> &'static str {
        match self {
            Posture::Stand => "std",
            Posture::Walk => "mv",
            Posture::Sit => "sit",
            Posture::Lay => "lay",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carry {
    pub item: u32,
    pub using: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pose {
    pub posture: Posture,
    pub gesture: Option<Gesture>,
    pub dance: Option<u8>,
    pub carry: Option<Carry>,
    pub body: u8,
    pub head: u8,
    pub counter: u32,
}

pub trait AssetSource {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub library: LibraryId,
    pub frame: AssetFrame,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub tint: Option<u32>,
}

struct Collected {
    kind: PartKind,
    id: u32,
    tint: Option<u32>,
    library: Option<LibraryId>,
}

#[derive(Clone, Copy)]
struct Request<'a> {
    figure: &'a [FigureEntry],
    pose: Pose,
    scale: Scale,
    only: Option<BodyPart>,
}

#[derive(Clone, Copy)]
struct AssetKey<'a> {
    scale: Scale,
    apd: &'a str,
    base: &'a str,
    kind: PartKind,
    id: u32,
    dir: u8,
    frame: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portrait {
    pub scale: Scale,
    pub dir: u8,
    pub head_only: bool,
}

pub fn standing_origin() -> (i32, i32) {
    let canvas = Geometry::Vertical.canvas();
    (-SCALE / 2 - (canvas.width - SCALE) / 2, -canvas.height + SCALE / 4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CanvasRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct Composer {
    name: String,
    collected: Vec<Collected>,
    hidden: Vec<PartKind>,
    canvas: CanvasRect,
}

impl Default for Composer {
    fn default() -> Self {
        Self { name: String::with_capacity(48), collected: Vec::new(), hidden: Vec::new(), canvas: CanvasRect::default() }
    }
}

pub struct Inputs<'a> {
    pub data: &'a FigureData,
    pub map: &'a FigureMap,
    pub animations: &'a Animations,
    pub actions: &'a Actions,
    pub dances: &'a [EffectAnimation],
}

fn arm_exception(kind: PartKind, apd: &str) -> bool {
    let left = [kind!("lh"), kind!("ls"), kind!("lc"), kind!("mcl")].contains(&kind);
    let right = [kind!("rh"), kind!("rs"), kind!("rc"), kind!("mcr")].contains(&kind);
    (left && apd == "wav")
        || (right && apd == "drk")
        || (kind == kind!("rh") && apd == "blw")
        || (kind == kind!("lh") && (apd == "sig" || apd == "respect"))
}

impl Composer {
    pub fn libraries(&mut self, inputs: &Inputs, figure: &[FigureEntry], pose: Pose, mut need: impl FnMut(LibraryId)) {
        self.collect(inputs, figure);
        self.hold(pose);
        for c in &self.collected {
            for kind in [c.kind, flipped_kind(c.kind)] {
                if let Some(lib) = inputs.map.library(kind, c.id) {
                    need(lib);
                }
            }
            if let Some(lib) = c.library {
                need(lib);
            }
        }
        if let Some(body) = inputs.map.find("hh_human_body") {
            need(body);
        }
    }

    fn collect(&mut self, inputs: &Inputs, figure: &[FigureEntry]) {
        self.collected.clear();
        self.hidden.clear();
        for entry in figure {
            let Some((settype, set)) = inputs.data.set(entry.kind, entry.set) else { continue };
            self.hidden.extend_from_slice(&set.hidden);
            let shared = set.parts.iter().find_map(|p| inputs.map.library(p.kind, p.id));
            for part in &set.parts {
                let tint = (part.color_index > 0 && part.kind != kind!("ey"))
                    .then(|| entry.colors.get(part.color_index as usize - 1))
                    .flatten()
                    .and_then(|&c| inputs.data.color(settype.palette, c));
                let library = inputs.map.library(part.kind, part.id).or(shared);
                self.collected.push(Collected { kind: part.kind, id: part.id, tint, library });
            }
        }
    }

    fn hold(&mut self, pose: Pose) {
        if let Some(carry) = pose.carry {
            self.collected.push(Collected { kind: kind!("ri"), id: carry.item, tint: None, library: None });
        }
    }

    fn resolve(&mut self, source: &impl AssetSource, library: &str, key: AssetKey) -> Option<AssetFrame> {
        let AssetKey { scale, apd, base, kind, id, dir, frame } = key;
        let prefix = scale.prefix();
        for (action, f) in [(apd, frame), (apd, 0), (base, frame), (base, 0)] {
            self.name.clear();
            let _ = write!(self.name, "{prefix}_{action}_{kind}_{id}_{dir}_{f}");
            if let Some(found) = source.frame(library, &self.name) {
                return Some(found);
            }
        }
        None
    }

    pub fn compose(&mut self, inputs: &Inputs, source: &impl AssetSource, figure: &[FigureEntry], pose: Pose, out: &mut Vec<Placed>) {
        self.compose_scaled(inputs, source, figure, pose, Scale::Large, out);
    }

    pub fn canvas(&self) -> CanvasRect {
        self.canvas
    }

    pub fn compose_scaled(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        pose: Pose,
        scale: Scale,
        out: &mut Vec<Placed>,
    ) {
        self.compose_parts(inputs, source, Request { figure, pose, scale, only: None }, out);
    }

    pub fn compose_portrait(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        portrait: Portrait,
        out: &mut Vec<Placed>,
    ) {
        let Portrait { scale, dir, head_only } = portrait;
        let pose = Pose { body: dir, head: dir, ..Pose::default() };
        let only = head_only.then_some(BodyPart::Head);
        self.compose_parts(inputs, source, Request { figure, pose, scale, only }, out);
    }

    fn compose_parts(&mut self, inputs: &Inputs, source: &impl AssetSource, request: Request, out: &mut Vec<Placed>) {
        let Request { figure, pose, scale, only } = request;
        out.clear();
        self.collect(inputs, figure);
        self.hold(pose);
        let carrying = pose.carry.map(|c| if c.using { Gesture::Use } else { Gesture::Carry });
        let mut active: Vec<&ActionDef> = ["std", pose.posture.state()]
            .into_iter()
            .chain(pose.gesture.map(Gesture::state))
            .chain(carrying.map(Gesture::state))
            .filter_map(|s| inputs.actions.get(s))
            .collect();
        active.sort_by_key(|a| std::cmp::Reverse(a.precedence));
        active.dedup_by(|a, b| a.state == b.state);
        let geometry = active.iter().filter(|a| a.main).min_by_key(|a| a.precedence).map_or(Geometry::Vertical, |a| a.geometry);
        let horizontal = geometry == Geometry::Horizontal;
        let (body_dir, head_dir) = match pose.posture {
            Posture::Lay => {
                let d = if pose.body == 0 { 4 } else { 2 };
                (d, d)
            }
            _ => (pose.body % 8, pose.head % 8),
        };
        let canvas = geometry.canvas();
        let base = if geometry == Geometry::Horizontal { "lay" } else { "std" };
        let (t0, t1) = match (pose.posture, body_dir) {
            (Posture::Lay, 4) => (-17, 17),
            (Posture::Lay, _) => (22, 17),
            _ => (0, 0),
        };
        let lift = if matches!(pose.posture, Posture::Sit | Posture::Lay) { SCALE / 2 } else { 0 };
        let room_x = -SCALE / 2 + t0 - (canvas.width - SCALE) / 2;
        let room_y = -canvas.height + SCALE / 4 + t1 + lift;
        self.canvas = CanvasRect { x: room_x, y: room_y, width: canvas.width, height: canvas.height };

        let dance: &[Override] = match pose.dance.filter(|_| pose.posture == Posture::Stand) {
            Some(d) => inputs.dances.get(d as usize - 1).map_or(&[], |e| e.frame(pose.counter)),
            None => &[],
        };
        for &part in paint_order(geometry, body_dir).iter().filter(|&&p| only.is_none_or(|o| o == p)) {
            let step = dance.iter().find(|o| o.part == part);
            let base_dir = if part == BodyPart::Head { head_dir } else { body_dir };
            let dir = step.map_or(base_dir, |o| (base_dir as i32 + o.dd).rem_euclid(8) as u8);
            let action = active
                .iter()
                .rev()
                .find(|a| inputs.actions.active_parts(&a.part_set).is_some_and(|set| items(part, geometry).iter().any(|i| set.contains(i))))
                .or(active.first())
                .copied();
            let action = step.and_then(|o| inputs.actions.by_id(&o.action)).or(action);
            let Some(action) = action else { continue };
            let (shift_x, shift_y) = step.map_or((0, 0), |o| (o.dx, o.dy));
            let action_apd: &str = match (&action.lay_apd, horizontal) {
                (Some(lay), true) => lay,
                _ => &action.apd,
            };
            let flipped = (4..=6).contains(&dir);
            let k = if action_apd == "lay" { 0 } else { 67 };
            for &item in items(part, geometry) {
                if self.hidden.contains(&item) || (dir == 7 && (item == kind!("fc") || item == kind!("ey"))) {
                    continue;
                }
                for i in 0..self.collected.len() {
                    let Collected { kind, id, tint, library: fallback } = self.collected[i];
                    if kind != item {
                        continue;
                    }
                    let exception = keeps_direction_when_flipped(kind) || arm_exception(kind, action_apd);
                    let (asset_kind, asset_dir, mirrored) = match (flipped, exception) {
                        (true, false) => (flipped_kind(kind), 6 - dir, true),
                        _ => (kind, dir, false),
                    };
                    let frame_index = step.map_or(pose.counter as usize, |o| o.frame as usize);
                    let (number, apd) = match inputs.animations.frames(&action.id, kind) {
                        Some(frames) if !frames.is_empty() => {
                            let f = &frames[frame_index % frames.len()];
                            (f.number, f.apd.as_deref().unwrap_or(action_apd))
                        }
                        _ => (0, action_apd),
                    };
                    let Some(library) = inputs.map.library(asset_kind, id).or_else(|| inputs.map.library(kind, id)).or(fallback) else {
                        continue;
                    };
                    let Some(frame) = self.resolve(
                        source,
                        inputs.map.name(library),
                        AssetKey { scale, apd, base, kind: asset_kind, id, dir: asset_dir, frame: number },
                    ) else {
                        continue;
                    };
                    let (oy, w) = (frame.reg_y as i32, frame.w as i32);
                    let ox = if frame.flip_h { w - frame.reg_x as i32 } else { frame.reg_x as i32 };
                    let y = canvas.dy + (canvas.height - 16) - oy;
                    let x = match (flipped, exception) {
                        (false, _) => canvas.reg_x + canvas.dx - ox,
                        (true, false) => canvas.reg_x + canvas.dx + k + ox - w,
                        (true, true) => canvas.reg_x + canvas.dx + k - 65 - ox,
                    };
                    let mirrored = mirrored != frame.flip_h;
                    out.push(Placed { library, frame, x: room_x + x + shift_x, y: room_y + y + shift_y, mirrored, tint });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl AssetSource for Fake {
        fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
            let known = [
                "h_std_bd_1_2_0",
                "h_std_hd_1_2_0",
                "h_std_lh_1_2_0",
                "h_std_rh_1_2_0",
                "h_wlk_bd_1_2_1",
                "h_std_hr_115_2_0",
                "h_wav_lh_1_2_0",
            ];
            (library == "hh_human_body" || library == "hair").then_some(())?;
            known.contains(&asset).then_some(AssetFrame {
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

    const ACTIONS: &str = r#"<actions>
        <action id="Move" state="mv" precedence="600" geometrytype="vertical" activepartset="walk" assetpartdefinition="wlk"/>
        <action id="Wave" state="wave" precedence="205" geometrytype="vertical" activepartset="handLeft" assetpartdefinition="wav"/>
        <action id="Default" precedence="1000" state="std" main="1" isdefault="1" geometrytype="vertical" activepartset="figure" assetpartdefinition="std"/></actions>"#;
    const PART_SETS: &str = r#"<partSets>
        <activePartSet id="figure"><activePart set-type="bd"/><activePart set-type="hd"/><activePart set-type="lh"/><activePart set-type="rh"/><activePart set-type="hr"/></activePartSet>
        <activePartSet id="walk"><activePart set-type="bd"/><activePart set-type="lh"/><activePart set-type="rh"/></activePartSet>
        <activePartSet id="handLeft"><activePart set-type="lh"/></activePartSet></partSets>"#;

    fn actions() -> Actions {
        Actions::parse(ACTIONS, PART_SETS).unwrap()
    }

    fn inputs() -> (FigureData, FigureMap, Animations) {
        let data = FigureData::parse_json(
            r#"{"figuredata":{"colors":{"palette":[{"id":1,"color":[{"id":1,"content":"FFCB98"},{"id":42,"content":"333333"}]}]},
               "sets":{"settype":[{"type":"hd","paletteid":1,"set":[{"id":180,"part":[{"type":"hd","id":1,"colorindex":1},{"type":"bd","id":1,"colorindex":1},{"type":"lh","id":1,"colorindex":1},{"type":"rh","id":1,"colorindex":1}]}]},
                                  {"type":"hr","paletteid":1,"set":[{"id":115,"part":[{"type":"hr","id":115,"colorindex":1}]}]}]}}}"#,
        )
        .unwrap();
        let map = FigureMap::parse(
            r#"<map><lib id="hh_human_body" revision="1"><part id="1" type="bd"/><part id="1" type="hd"/><part id="1" type="lh"/><part id="1" type="rh"/></lib><lib id="hair" revision="2"><part id="115" type="hr"/></lib></map>"#,
        )
        .unwrap();
        let anim = Animations::parse(r#"<animationSet><action id="Move"><part set-type="bd"><frame number="0" assetpartdefinition="wlk"/><frame number="1" assetpartdefinition="wlk"/></part></action></animationSet>"#).unwrap();
        (data, map, anim)
    }

    #[test]
    fn composes_standing_figure_in_paint_order() {
        let (data, map, animations) = inputs();
        let figure = crate::figure::parse_figure("hd-180-1.hr-115-42");
        let mut c = Composer::default();
        let mut out = Vec::new();
        let actions = actions();
        let inputs = Inputs { data: &data, map: &map, animations: &animations, actions: &actions, dances: &[] };
        c.compose(
            &inputs,
            &Fake,
            &figure,
            Pose { posture: Posture::Stand, gesture: None, dance: None, carry: None, body: 2, head: 2, counter: 0 },
            &mut out,
        );
        let libs: Vec<&str> = out.iter().map(|p| map.name(p.library)).collect();
        assert_eq!(libs, vec!["hh_human_body", "hh_human_body", "hh_human_body", "hair", "hh_human_body"]);
        let bd = out[1];
        assert_eq!((bd.x, bd.y), (-32 + 22, -50), "unflipped part: obj + (-32 - ox, -oy)");
        assert_eq!(bd.tint, Some(0xFFCB98));
        assert_eq!(out[3].tint, Some(0x333333));
        let mut needed = Vec::new();
        c.libraries(&inputs, &figure, Pose::default(), |l| needed.push(map.name(l).to_string()));
        assert!(needed.iter().any(|n| n == "hair") && needed.iter().any(|n| n == "hh_human_body"));
    }

    #[test]
    fn mirrors_for_west_facing_and_walks() {
        let (data, map, animations) = inputs();
        let figure = crate::figure::parse_figure("hd-180-1");
        let mut c = Composer::default();
        let mut out = Vec::new();
        let actions = actions();
        let inputs = Inputs { data: &data, map: &map, animations: &animations, actions: &actions, dances: &[] };
        c.compose(
            &inputs,
            &Fake,
            &figure,
            Pose { posture: Posture::Stand, gesture: None, dance: None, carry: None, body: 4, head: 4, counter: 0 },
            &mut out,
        );
        let bd = out.iter().find(|p| p.mirrored && p.frame.w == 20).unwrap();
        assert_eq!(bd.x, -45 + 13 + 67 - 22 - 20);
        c.compose(
            &inputs,
            &Fake,
            &figure,
            Pose { posture: Posture::Walk, gesture: None, dance: None, carry: None, body: 2, head: 2, counter: 1 },
            &mut out,
        );
        assert!(!out.is_empty());
    }

    #[derive(Default)]
    struct Recorder(std::cell::RefCell<Vec<String>>);
    impl AssetSource for Recorder {
        fn frame(&self, _: &str, asset: &str) -> Option<AssetFrame> {
            self.0.borrow_mut().push(asset.to_string());
            Fake.frame("hh_human_body", asset)
        }
    }

    #[test]
    fn wave_moves_only_the_left_arm() {
        let (data, map, animations) = inputs();
        let actions = actions();
        let inputs = Inputs { data: &data, map: &map, animations: &animations, actions: &actions, dances: &[] };
        let figure = crate::figure::parse_figure("hd-180-1");
        let rec = Recorder::default();
        let mut out = Vec::new();
        Composer::default().compose(
            &inputs,
            &rec,
            &figure,
            Pose { posture: Posture::Stand, gesture: Some(Gesture::Wave), dance: None, carry: None, body: 2, head: 2, counter: 0 },
            &mut out,
        );
        let asked = rec.0.borrow();
        assert!(asked.iter().any(|a| a == "h_wav_lh_1_2_0"));
        assert!(asked.iter().any(|a| a == "h_std_rh_1_2_0"));
        assert!(!asked.iter().any(|a| a.starts_with("h_wav_rh") || a.starts_with("h_wav_bd")));
    }
}
