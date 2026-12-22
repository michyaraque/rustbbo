use std::fmt::Write;

use assets::library::AssetFrame;

use crate::actions::{ActionId, Actions};
use crate::animation::Animations;
pub use crate::data::Scale;
use crate::data::{BodyPart, Geometry, is_flipped, keeps_direction_when_flipped};
use crate::effects::{AvatarTint, EffectMap, EffectRef, Effects, LayerKind};
use crate::figure::{FigureData, FigureEntry, FigureMap, LibraryId};
use crate::geometry::{AvatarGeometry, AvatarSet, Canvas, DynamicItem};
use crate::kind;
use crate::kind::PartKind;
use crate::memory::Memories;
use crate::param::Param;
use crate::pose::HOLD;
pub use crate::pose::{Carry, EffectPose, Expression, GameAction, Gesture, Pose, Posture};

pub const SCALE: i32 = 64;
const PICTURE_LEFT: i32 = 33;
const PICTURE_LAY: i32 = 53;
const PICTURE_FLIP: i32 = 65;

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
    pub alpha: u8,
    pub picture: (i32, i32),
}

impl Placed {
    pub fn clipped(&self, canvas: CanvasRect) -> Option<Self> {
        let (w, h) = (i32::from(self.frame.w), i32::from(self.frame.h));
        let (left, top) = (self.x.max(canvas.x), self.y.max(canvas.y));
        let (right, bottom) = ((self.x + w).min(canvas.x + canvas.width), (self.y + h).min(canvas.y + canvas.height));
        if left >= right || top >= bottom {
            return None;
        }
        let skipped = if self.mirrored { self.x + w - right } else { left - self.x };
        let frame = AssetFrame {
            x: self.frame.x + skipped as u16,
            y: self.frame.y + (top - self.y) as u16,
            w: (right - left) as u16,
            h: (bottom - top) as u16,
            ..self.frame
        };
        Some(Self { frame, x: left, y: top, ..*self })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSprite {
    pub library: LibraryId,
    pub frame: AssetFrame,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub static_y: bool,
    pub depth: f64,
    pub additive: bool,
    pub is_halved: bool,
}

const STANDING_DEPTH: f64 = -0.01;
const LAYING_DEPTH: f64 = -0.409;
const SPRITE_DEPTH: f64 = 0.001;
const RESERVED_SPRITES: usize = 2;
const BODY_SPRITE: &str = "avatar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portrait {
    pub scale: Scale,
    pub dir: u8,
    pub head_only: bool,
}

pub fn standing_origin() -> (i32, i32) {
    let (w, h) = (90, 130);
    (-SCALE / 2 - (w - SCALE) / 2, -h + SCALE / 4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CanvasRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Composed {
    pub parts: Vec<Placed>,
    pub sprites: Vec<EffectSprite>,
    pub canvas: CanvasRect,
    pub shift: (i32, i32),
    pub depth: f64,
    pub tint: Option<AvatarTint>,
    pub lift: i32,
    pub period: usize,
}

const FALLEN_SHIFT: (i32, i32) = (20, 32);

pub struct Inputs<'a> {
    pub data: &'a FigureData,
    pub map: &'a FigureMap,
    pub animations: &'a Animations,
    pub actions: &'a Actions,
    pub geometry: &'a AvatarGeometry,
    pub effects: &'a Effects,
    pub effect_map: &'a EffectMap,
}

const EFFECT_STATE: &str = "fx";

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EffectRise {
    pub head: f64,
    pub figure: f64,
}

#[derive(Clone, Copy)]
struct Active {
    action: ActionId,
    param: Param,
    start: u32,
    overriding: Param,
    animation: Option<EffectRef>,
}

impl Active {
    fn plain(action: ActionId, param: Param) -> Self {
        Self { action, param, start: 0, overriding: Param::default(), animation: None }
    }
}

#[derive(Clone, Copy)]
enum Frames {
    Count(u32),
    Part(ActionId),
}

#[derive(Clone, Copy)]
struct Container {
    kind: PartKind,
    id: Param,
    flipped: PartKind,
    tint: Option<u32>,
    alpha: u8,
    frames: Frames,
    libs: (u16, u16),
}

#[derive(Clone, Copy)]
struct Drawn {
    library: LibraryId,
    laid: bool,
    frame: AssetFrame,
    reg: (i32, i32),
    exception: bool,
    tint: Option<u32>,
    alpha: u8,
}

#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    pub figure: &'a [FigureEntry],
    pub pose: Pose,
    pub scale: Scale,
    pub set: AvatarSet,
}

#[derive(Clone, Copy)]
struct Target {
    scale: Scale,
    canvas: Canvas,
    origin: (i32, i32),
}

#[derive(Default)]
pub struct Composer {
    is_halved: bool,
    name: String,
    key: String,
    actions: Vec<Active>,
    snapshot: Vec<Active>,
    assigned: [Option<u8>; 11],
    dynamic: Vec<DynamicItem>,
    appended: Vec<(PartKind, Option<u32>)>,
    hidden: Vec<PartKind>,
    items: Vec<PartKind>,
    active_parts: Vec<PartKind>,
    containers: Vec<Container>,
    figure_parts: Vec<Container>,
    libs: Vec<LibraryId>,
    figure_libs: Vec<LibraryId>,
    drawn: Vec<Drawn>,
    sprites: Vec<EffectSprite>,
    canvas: CanvasRect,
    avatar_shift: (i32, i32),
    depth: f64,
    tint: Option<AvatarTint>,
    geometry: Geometry,
    lift: i32,
    period: usize,
    pub(crate) memories: Memories,
}

const BODY: &str = "hh_human_body";
const ITEMS: &str = "hh_human_item";

fn wrap_direction(dir: i32, offset: i32) -> u8 {
    let mut d = dir + offset;
    if offset < 0 {
        if d < 0 {
            d += 8;
        } else if d > 7 {
            d = 8 - d;
        }
    } else if d < 0 {
        d += 8;
    } else if d > 7 {
        d -= 8;
    }
    d.clamp(0, 7) as u8
}

fn normalize(dir: i32) -> u8 {
    dir.rem_euclid(8) as u8
}

impl Composer {
    pub fn canvas(&self) -> CanvasRect {
        self.canvas
    }

    pub fn sprites(&self) -> &[EffectSprite] {
        &self.sprites
    }

    pub fn avatar_shift(&self) -> (i32, i32) {
        self.avatar_shift
    }

    pub fn effect_rise(&mut self, inputs: &Inputs, pose: Pose) -> EffectRise {
        self.dynamic.clear();
        self.appended.clear();
        self.request_actions(inputs, pose);
        self.sort_actions(inputs);
        let is_effect = |action: ActionId| &*inputs.actions.def(action).state == EFFECT_STATE;
        let Some(effect) = self.actions.iter().copied().find(|a| is_effect(a.action)) else { return EffectRise::default() };
        let Some(animation) = effect.animation.map(|r| inputs.effects.at(r)) else { return EffectRise::default() };
        let mut head = None;
        for i in 0..self.actions.len() {
            if !inputs.actions.def(self.actions[i].action).apd.is_empty() && self.active_body_parts(inputs, i)[BodyPart::Head.index()] {
                head = Some(self.actions[i]);
            }
        }
        EffectRise {
            head: head.filter(|a| is_effect(a.action)).map_or(0.0, |a| animation.head_rise(a.overriding.as_str())),
            figure: animation.avatar_rise(pose.body),
        }
    }

    pub fn tint(&self) -> Option<AvatarTint> {
        self.tint
    }

    pub fn depth(&self) -> f64 {
        self.depth
    }

    pub fn period(&self) -> usize {
        self.period
    }

    pub fn posture_offset(&self) -> i32 {
        self.lift
    }

    pub fn libraries(&mut self, inputs: &Inputs, figure: &[FigureEntry], pose: Pose, mut need: impl FnMut(LibraryId)) {
        self.collect_figure_libs(inputs, figure, pose);
        for &lib in &self.figure_libs {
            need(lib);
        }
    }

    pub fn compose(&mut self, inputs: &Inputs, source: &impl AssetSource, figure: &[FigureEntry], pose: Pose, out: &mut Vec<Placed>) {
        self.compose_scaled(inputs, source, figure, pose, Scale::Large, out);
    }

    pub fn compose_into(&mut self, inputs: &Inputs, source: &impl AssetSource, figure: &[FigureEntry], pose: Pose, scale: Scale, out: &mut Composed) {
        self.compose_request(inputs, source, Request { figure, pose, scale, set: AvatarSet::Full }, out);
    }

    pub fn compose_halved_into(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        pose: Pose,
        out: &mut Composed,
    ) {
        self.is_halved = true;
        self.compose_into(inputs, source, figure, pose, Scale::Large, out);
        self.is_halved = false;
    }

    pub(crate) fn compose_request(&mut self, inputs: &Inputs, source: &impl AssetSource, request: Request, out: &mut Composed) {
        self.compose_parts(inputs, source, request, &mut out.parts);
        out.sprites.clear();
        out.sprites.extend_from_slice(&self.sprites);
        out.canvas = self.canvas;
        out.shift = self.avatar_shift;
        out.depth = self.depth;
        out.tint = self.tint;
        out.lift = self.lift;
        out.period = self.period;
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
        self.compose_parts(inputs, source, Request { figure, pose, scale, set: AvatarSet::Full }, out);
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
        let set = if head_only { AvatarSet::Head } else { AvatarSet::Full };
        self.compose_parts(inputs, source, Request { figure, pose, scale, set }, out);
    }

    fn push_action(&mut self, inputs: &Inputs, state: &str, param: Param, start: u32) {
        if let Some(action) = inputs.actions.state(state)
            && !self.actions.iter().any(|a| a.action == action && a.param == param)
        {
            self.actions.push(Active { action, param, start, overriding: Param::default(), animation: None });
        }
    }

    fn request_actions(&mut self, inputs: &Inputs, pose: Pose) {
        self.actions.clear();
        let since = pose.since;
        let parameter = if let Posture::Game(action) = pose.posture { action.parameter() } else { "" };
        self.push_action(inputs, pose.posture.state(), Param::new(parameter), since);
        if let Some(g) = pose.gesture {
            self.push_action(inputs, g.state(), Param::default(), since);
        }
        if let Some(d) = pose.dance {
            self.push_action(inputs, "dance", Param::number(d as u32), since);
        }
        if let Some(sign) = pose.sign {
            self.push_action(inputs, "sign", Param::number(sign), since);
        }
        if let Some(carry) = pose.carry {
            let item = Param::number(carry.item);
            for (state, on) in [("cri", true), ("usei", carry.using)] {
                if let Some(def) = inputs.actions.get(state).filter(|_| on) {
                    let param = def.parameter(item.as_str());
                    self.push_action(inputs, state, param, since);
                }
            }
        }
        if pose.talk {
            self.push_action(inputs, "talk", Param::default(), since);
        }
        if pose.sleep {
            self.push_action(inputs, "Sleep", Param::default(), since);
        }
        if let Some(expression) = pose.expression {
            let (state, param) = expression.action();
            self.push_action(inputs, state, Param::new(param), since);
        }
        if let Some(effect) = pose.effect {
            self.push_action(inputs, "fx", Param::number(effect.id), effect.start);
        }
    }

    fn sort_actions(&mut self, inputs: &Inputs) {
        let actions = inputs.actions;
        self.snapshot.clear();
        self.snapshot.append(&mut self.actions);
        for a in &self.snapshot {
            let def = actions.def(a.action);
            let prevented = self.snapshot.iter().any(|other| {
                let o = actions.def(other.action);
                o.prevents.iter().chain(o.type_prevents(other.param.as_str())).any(|p| {
                    if &*def.state == "fx" { p.strip_prefix("fx.").is_some_and(|rest| rest == a.param.as_str()) } else { **p == *def.state }
                })
            });
            if !prevented {
                self.actions.push(*a);
            }
        }
        self.actions.sort_by_key(|a| std::cmp::Reverse(actions.def(a.action).precedence));
        for i in 0..self.actions.len() {
            let def = actions.def(self.actions[i].action);
            if !def.animation {
                continue;
            }
            let unnamed = self.actions[i].param.is_empty();
            if unnamed {
                self.actions[i].param = Param::new("1");
            }
            self.key.clear();
            let _ = write!(self.key, "{}.{}", def.state, self.actions[i].param);
            let animation = inputs.effects.find(&self.key);
            self.actions[i].animation = animation;
            if let Some(anim) = animation.map(|r| inputs.effects.at(r)).filter(|_| !unnamed) {
                let is_active = |state: &str| self.actions.iter().any(|a| *actions.def(a.action).state == *state);
                let overriding = anim.overridden_by(is_active).map_or_else(Param::default, Param::new);
                self.actions[i].overriding = overriding;
            }
        }
    }

    fn active_body_parts(&mut self, inputs: &Inputs, index: usize) -> [bool; 11] {
        let mut set = [false; 11];
        let active = self.actions[index];
        let def = inputs.actions.def(active.action);
        let geometry = def.geometry;
        if def.animation {
            let Some(anim) = active.animation.map(|r| inputs.effects.at(r)) else { return set };
            anim.animated_body_parts(active.overriding.as_str(), |p| set[p.index()] = true);
            for &item in &anim.removes {
                if let Some(p) = inputs.geometry.body_part_of(geometry, item, &self.dynamic) {
                    set[p.index()] = true;
                }
            }
            for add in &anim.adds {
                if !inputs.geometry.has_body_part(geometry, add.align) {
                    continue;
                }
                let known = inputs.geometry.has_item(geometry, add.align, add.id)
                    || self.dynamic.iter().any(|d| d.geometry == geometry && d.part == add.align && d.kind == add.id);
                if !known {
                    self.dynamic.push(DynamicItem { geometry, part: add.align, kind: add.id });
                }
                if !self.appended.iter().any(|(k, _)| *k == add.id) {
                    self.appended.push((add.id, add.base.is_empty().then_some(1)));
                }
                set[add.align.index()] = true;
            }
            return set;
        }
        for &kind in inputs.actions.active_parts(&def.part_set) {
            if let Some(p) = inputs.geometry.body_part_of(geometry, kind, &self.dynamic) {
                set[p.index()] = true;
            }
        }
        set
    }

    fn append_to_figure(&self, inputs: &Inputs, kind: PartKind) -> Option<Option<u32>> {
        let base = inputs.actions.part(kind);
        if let Some(&(_, static_id)) = self.appended.iter().find(|(k, _)| *k == kind) {
            return Some(static_id.or(base.and_then(|p| p.static_id)));
        }
        base.filter(|p| p.append_to_figure).map(|p| p.static_id)
    }

    fn compose_parts(&mut self, inputs: &Inputs, source: &impl AssetSource, request: Request, out: &mut Vec<Placed>) {
        let Request { figure, pose, scale, set } = request;
        out.clear();
        self.sprites.clear();
        self.dynamic.clear();
        self.appended.clear();
        self.avatar_shift = (0, 0);
        self.depth = STANDING_DEPTH;
        self.tint = None;
        self.canvas = CanvasRect::default();
        self.request_actions(inputs, pose);
        self.sort_actions(inputs);
        let default = inputs.actions.default_action();
        self.assigned = [None; 11];
        let mut main: Option<ActionId> = default;
        let mut turning: Option<(EffectRef, Active)> = None;
        self.period = 1;
        for i in 0..self.actions.len() {
            let def = inputs.actions.def(self.actions[i].action);
            self.period = self.period.max(inputs.animations.period(&def.id));
            if def.apd.is_empty() {
                continue;
            }
            if def.main {
                main = Some(self.actions[i].action);
            }
            let parts = self.active_body_parts(inputs, i);
            for (slot, on) in self.assigned.iter_mut().zip(parts) {
                if on {
                    *slot = Some(i as u8);
                }
            }
            if let Some(found) = self.actions[i].animation {
                let anim = inputs.effects.at(found);
                self.period = self.period.max(anim.period());
                if anim.has_direction() {
                    turning = Some((found, self.actions[i]));
                }
                if anim.avatar.is_some() {
                    self.tint = anim.avatar;
                }
            }
        }
        let Some(main) = main else { return };
        let main_def = inputs.actions.def(main);
        let geometry = main_def.geometry;
        self.geometry = geometry;
        let lay = &*main_def.state == "lay";
        let requested_body = if pose.posture == Posture::Lay { if pose.body % 8 == 0 { 4 } else { 2 } } else { pose.body % 8 };
        let requested_head = match pose.posture {
            Posture::Lay => requested_body,
            posture if posture.is_fallen() => (pose.head + pose.head % 2) % 8,
            _ => pose.head % 8,
        };
        let offset = turning.map_or(0, |(found, active)| {
            inputs.effects.at(found).direction_offset(pose.counter as i64 - active.start as i64, active.overriding.as_str())
        });
        let body_dir = normalize(requested_body as i32 + offset);
        let head_turn_prevented = self.actions.iter().any(|a| {
            let def = inputs.actions.def(a.action);
            !(&*def.state == "Sleep" && !lay) && def.prevents_head_turn(a.param.as_str())
        });
        let head_dir = if head_turn_prevented { body_dir } else { normalize(requested_head as i32 + offset) };
        let Some(canvas) = inputs.geometry.canvas(scale, geometry) else { return };
        let mut canvas_offset = ([0, 0], 0.0);
        for a in &self.actions {
            if let Some(o) = inputs.actions.def(a.action).offsets(scale, body_dir) {
                canvas_offset = o;
            }
        }
        let ([tx, ty], tz) = canvas_offset;
        let resting = if pose.posture == Posture::Lay { LAYING_DEPTH } else { STANDING_DEPTH };
        self.depth = resting + tz;
        let size = scale.size();
        self.lift = if matches!(pose.posture, Posture::Sit | Posture::Lay) { size / 2 } else { 0 };
        let room_x = (-size + 2 * tx - (canvas.width - size)) / 2;
        let fallen = if pose.posture.is_fallen() { size * FALLEN_SHIFT.0 / FALLEN_SHIFT.1 } else { 0 };
        let room_y = -canvas.height + size / 4 + ty + self.lift + fallen;
        self.canvas = CanvasRect { x: room_x, y: room_y, width: canvas.width, height: canvas.height };
        self.collect_figure_libs(inputs, figure, pose);
        let target = Target { scale, canvas, origin: (room_x, room_y) };
        let count = inputs.geometry.body_parts(set, geometry, body_dir).len();
        for n in (0..count).rev() {
            let part = inputs.geometry.body_parts(set, geometry, body_dir)[n];
            let dir = if part == BodyPart::Head { head_dir } else { body_dir };
            self.body_part(inputs, source, figure, (part, dir), target, pose.counter, default, out);
        }
        let sprite_scale = if self.is_halved { Scale::Small } else { scale };
        self.place_sprites(inputs, source, pose.counter, body_dir, (sprite_scale, resting));
    }

    fn collect_figure_libs(&mut self, inputs: &Inputs, figure: &[FigureEntry], pose: Pose) {
        self.figure_libs.clear();
        for entry in figure {
            let Some((_, set)) = inputs.data.set(entry.kind, entry.set) else { continue };
            for part in &set.parts {
                for lib in inputs.map.libraries(part.kind, part.id) {
                    if !self.figure_libs.contains(&lib) {
                        self.figure_libs.push(lib);
                    }
                }
            }
        }
        if let Some(effect) = pose.effect {
            self.key.clear();
            let _ = write!(self.key, "{}", effect.id);
            for &lib in inputs.effect_map.libraries(&self.key) {
                if !self.figure_libs.contains(&lib) {
                    self.figure_libs.push(lib);
                }
            }
        }
        if let Some(dance) = pose.dance {
            self.key.clear();
            let _ = write!(self.key, "dance.{dance}");
            for &lib in inputs.effect_map.libraries(&self.key) {
                if !self.figure_libs.contains(&lib) {
                    self.figure_libs.push(lib);
                }
            }
        }
        for name in [BODY, ITEMS] {
            if let Some(lib) = inputs.map.find(name)
                && !self.figure_libs.contains(&lib)
            {
                self.figure_libs.push(lib);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn body_part(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        (part, base_dir): (BodyPart, u8),
        target: Target,
        counter: u32,
        default: Option<ActionId>,
        out: &mut Vec<Placed>,
    ) {
        let assigned = self.assigned[part.index()].map(|i| self.actions[i as usize]);
        let Some(body_action) = assigned.or_else(|| default.map(|a| Active::plain(a, Param::default()))) else { return };
        let scale = target.scale;
        let def = inputs.actions.def(body_action.action);
        let mut frame = if def.start_from_zero { counter as i64 - body_action.start as i64 } else { counter as i64 };
        if body_action.param.as_str() == HOLD {
            frame = frame.min(inputs.animations.frame_count(&def.id) as i64 - 1).max(0);
        }
        let mut dir = base_dir;
        let mut apd_action = body_action;
        let mut parts_action = body_action;
        let mut shift = (0, 0);
        self.hidden.clear();
        let halving = if scale == Scale::Large { 1 } else { 2 };
        let mut layer_items: &[(PartKind, Param)] = &[];
        if def.animation
            && let Some(anim) = body_action.animation.map(|r| inputs.effects.at(r))
        {
            let elapsed = counter as i64 - body_action.start as i64;
            if let Some(layer) = anim.layer(elapsed, part, body_action.overriding.as_str()) {
                shift = (layer.dx, layer.dy);
                frame = layer.frame as i64;
                let layer_action = layer.action.as_deref().and_then(|id| inputs.actions.by_id(id)).map(|a| Active::plain(a, layer.base));
                if let Some(a) = layer_action {
                    apd_action = a;
                    if layer.kind == LayerKind::BodyPart {
                        parts_action = a;
                    }
                }
                dir = wrap_direction(base_dir as i32, layer.dd);
                layer_items = &layer.items;
            }
            self.hidden.extend_from_slice(&anim.removes);
        }
        let parts_def = inputs.actions.def(parts_action.action);
        let (fx, fy) = inputs.animations.offset(&parts_def.id, dir, frame.max(0) as u32, part);
        let offset = if self.is_halved {
            (shift.0 + 2 * fx, shift.1 + 2 * fy)
        } else {
            ((shift.0 + fx * halving) / halving, (shift.1 + fy * halving) / halving)
        };
        self.collect_parts(inputs, figure, part, dir, parts_action, layer_items);
        let flipped = is_flipped(dir);
        let mut apd: &str = &inputs.actions.def(apd_action.action).apd;
        let base = if self.geometry == Geometry::Horizontal { "lay" } else { "std" };
        self.drawn.clear();
        for idx in (0..self.containers.len()).rev() {
            let c = self.containers[idx];
            if (dir == 7 && (c.kind == kind!("fc") || c.kind == kind!("ey"))) || (c.kind == kind!("ri") && c.id.is_empty()) {
                continue;
            }
            let (number, frame_apd) = match c.frames {
                Frames::Count(n) => (frame.rem_euclid(n.max(1) as i64) as u32, None),
                Frames::Part(action) => match inputs.animations.frames(&inputs.actions.def(action).id, c.kind) {
                    Some(list) if !list.is_empty() => {
                        let f = &list[frame.rem_euclid(list.len() as i64) as usize];
                        (f.number as u32, f.apd.as_deref())
                    }
                    _ => (0, None),
                },
            };
            if let Some(a) = frame_apd {
                apd = a;
            }
            let exception = flipped && keeps_direction_when_flipped(c.kind, apd);
            let (asset_kind, asset_dir) = if flipped && !exception { (c.flipped, 6 - dir) } else { (c.kind, dir) };
            let Some((library, found)) = self.resolve(inputs, source, c, (scale, apd, base), (asset_kind, asset_dir, number)) else {
                continue;
            };
            let w = found.w as i32;
            let ox = if found.flip_h { w - found.reg_x as i32 } else { found.reg_x as i32 };
            let ox = if exception { ox + if self.is_halved { 2 * Scale::Small.exception_shift() } else { scale.exception_shift() } } else { ox };
            let laid = apd == "lay";
            self.drawn.push(Drawn { library, laid, frame: found, reg: (ox, found.reg_y as i32), exception, tint: c.tint, alpha: c.alpha });
        }
        if self.drawn.is_empty() {
            return;
        }
        let shift_x = if flipped && apd != "lay" { if self.is_halved { 2 * Scale::Small.flip_shift() } else { scale.flip_shift() } } else { 0 };
        let reg_x = |d: &Drawn| if d.exception { -d.reg.0 + d.frame.w as i32 } else { d.reg.0 };
        let left = self.drawn.iter().map(|d| -reg_x(d)).min().unwrap_or(0);
        let right = self.drawn.iter().map(|d| -reg_x(d) + d.frame.w as i32).max().unwrap_or(0);
        let top = self.drawn.iter().map(|d| -d.reg.1).min().unwrap_or(0);
        let width = right - left;
        let canvas = target.canvas;
        let union_x = if flipped { -right } else { left } + shift_x;
        let px = (2 * (union_x + offset.0 + canvas.dx) + (canvas.width - scale.size())) / 2;
        let py = canvas.height - scale.floor_margin() + top + offset.1 + canvas.dy;
        let (room_x, room_y) = target.origin;
        for d in &self.drawn {
            let w = d.frame.w as i32;
            let local = -left - reg_x(d);
            let x = if flipped { width - (local + w) } else { local };
            let own = -d.reg.0 - PICTURE_LEFT + if d.laid { PICTURE_LAY } else { 0 };
            let picture_x = match (flipped, d.exception) {
                (false, _) => own,
                (true, true) => own + PICTURE_FLIP,
                (true, false) => -own - w,
            };
            out.push(Placed {
                library: d.library,
                frame: d.frame,
                x: room_x + px + x,
                y: room_y + py - top - d.reg.1,
                mirrored: (flipped != d.exception) != d.frame.flip_h,
                tint: d.tint,
                alpha: d.alpha,
                picture: (picture_x + offset.0, offset.1 - d.reg.1),
            });
        }
    }

    fn collect_parts(
        &mut self,
        inputs: &Inputs,
        figure: &[FigureEntry],
        part: BodyPart,
        dir: u8,
        action: Active,
        items: &[(PartKind, Param)],
    ) {
        let def = inputs.actions.def(action.action);
        self.containers.clear();
        self.figure_parts.clear();
        self.libs.clear();
        self.active_parts.clear();
        self.active_parts.extend_from_slice(inputs.actions.active_parts(&def.part_set));
        let anim = action.animation.filter(|_| def.animation).map(|r| inputs.effects.at(r));
        let count = anim.map_or(1, |a| a.frame_count(action.overriding.as_str()).max(1) as u32);
        if let Some(anim) = anim {
            let mut animated = false;
            anim.animated_body_parts(action.overriding.as_str(), |p| animated |= p == part);
            if animated {
                for d in self.dynamic.iter().filter(|d| d.part == part && d.geometry == self.geometry) {
                    self.active_parts.push(d.kind);
                }
            }
        }
        let frames = |kind: PartKind| {
            if inputs.animations.frames(&def.id, kind).is_some() { Frames::Part(action.action) } else { Frames::Count(count) }
        };
        inputs.geometry.items(self.geometry, part, dir, &self.dynamic, &mut self.items);
        for entry in figure {
            if items.iter().any(|(k, _)| *k == entry.kind) {
                continue;
            }
            let Some((settype, set)) = inputs.data.set(entry.kind, entry.set) else { continue };
            if !inputs.data.has_palette(settype.palette) {
                continue;
            }
            let lib_start = self.libs.len();
            for p in &set.parts {
                for lib in inputs.map.libraries(p.kind, p.id) {
                    if !self.libs[lib_start..].contains(&lib) {
                        self.libs.push(lib);
                    }
                }
            }
            let libs = (lib_start as u16, self.libs.len() as u16);
            self.hidden.extend_from_slice(&set.hidden);
            for p in set.parts.iter().filter(|p| self.items.contains(&p.kind)) {
                let tint = (p.color_index > 0 && p.kind != kind!("ey"))
                    .then(|| entry.colors.get(p.color_index as usize - 1))
                    .flatten()
                    .and_then(|&c| inputs.data.color(settype.palette, c));
                self.figure_parts.push(Container {
                    kind: p.kind,
                    id: Param::number(p.id),
                    flipped: inputs.actions.flipped(p.kind),
                    tint,
                    alpha: 255,
                    frames: frames(p.kind),
                    libs,
                });
            }
        }
        for i in 0..self.items.len() {
            let kind = self.items[i];
            let mut worn = self.figure_parts.iter().filter(|c| c.kind == kind).peekable();
            if let Some(&(_, base)) = items.iter().find(|(k, _)| *k == kind) {
                let tint = worn.last().and_then(|c| c.tint).filter(|_| kind != kind!("ey"));
                self.containers.push(Container {
                    kind,
                    id: base,
                    flipped: kind,
                    tint,
                    alpha: 255,
                    frames: frames(kind),
                    libs: (0, 0),
                });
                continue;
            }
            if worn.peek().is_some() {
                if !self.hidden.contains(&kind) {
                    self.containers.extend(worn);
                }
                continue;
            }
            if !self.active_parts.contains(&kind) || inputs.geometry.body_part_of(self.geometry, kind, &self.dynamic) != Some(part) {
                continue;
            }
            let Some(static_id) = self.append_to_figure(inputs, kind) else { continue };
            let id = match static_id {
                Some(s) => Param::number(s),
                None if action.param.is_empty() => Param::new("1"),
                None => action.param,
            };
            let blend = anim.and_then(|a| a.add(kind)).map_or(1.0, |a| a.blend);
            let alpha = (blend.clamp(0.0, 1.0) * 255.0).round() as u8;
            self.containers.push(Container { kind, id, flipped: kind, tint: None, alpha, frames: frames(kind), libs: (0, 0) });
        }
    }

    fn resolve(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        c: Container,
        (scale, apd, base): (Scale, &str, &str),
        (kind, dir, frame): (PartKind, u8, u32),
    ) -> Option<(LibraryId, AssetFrame)> {
        let prefix = scale.prefix();
        let numeric = c.id.as_str().parse::<u32>().ok();
        for (action, f) in [(apd, frame), (apd, 0), (base, frame), (base, 0)] {
            self.name.clear();
            let _ = write!(self.name, "{prefix}_{action}_{kind}_{}_{dir}_{f}", c.id);
            let own = numeric.into_iter().flat_map(|id| inputs.map.libraries(kind, id).chain(inputs.map.libraries(c.kind, id)));
            let set = self.libs[c.libs.0 as usize..c.libs.1 as usize].iter().copied();
            let all = self.figure_libs.iter().copied();
            for lib in own.chain(set).chain(all) {
                if let Some(found) = source.frame(inputs.map.name(lib), &self.name) {
                    return Some((lib, found));
                }
            }
        }
        None
    }

    fn place_sprites(&mut self, inputs: &Inputs, source: &impl AssetSource, counter: u32, dir: u8, (scale, resting): (Scale, f64)) {
        let size = scale.size();
        let shown = |a: &Active| a.animation.map_or(0, |r| inputs.effects.at(r).sprites.iter().filter(|s| &*s.id != BODY_SPRITE).count());
        let layers = RESERVED_SPRITES + self.actions.iter().map(shown).sum::<usize>();
        for i in 0..self.actions.len() {
            let active = self.actions[i];
            let Some(anim) = active.animation.map(|r| inputs.effects.at(r)) else { continue };
            let def = inputs.actions.def(active.action);
            let effect = &*def.state == "fx";
            let elapsed = counter as i64 - if effect { active.start as i64 } else { 0 };
            self.key.clear();
            if effect {
                let _ = write!(self.key, "{}", active.param);
            } else {
                let _ = write!(self.key, "{}.{}", def.state, active.param);
            }
            let libraries = inputs.effect_map.libraries(&self.key);
            for sprite in &anim.sprites {
                let layer = anim.sprite_layer(elapsed, &sprite.id, "");
                let [ox, oy, oz] = sprite.offset(dir);
                let (mut dx, mut dy) = (ox, oy);
                if let Some(l) = layer {
                    dx += l.dx;
                    dy += l.dy;
                }
                let scaled = |at: i32, moved: i32| if scale == Scale::Small { (2 * at + moved) / 2 } else { at + moved };
                if &*sprite.id == BODY_SPRITE {
                    let (x, y) = (self.canvas.x + self.avatar_shift.0, self.canvas.y + self.avatar_shift.1);
                    self.avatar_shift = (scaled(x, dx) - self.canvas.x, scaled(y, dy) - self.canvas.y);
                    continue;
                }
                let mut sdir = if sprite.directions { dir as i32 } else { 0 } + layer.map_or(0, |l| l.dd);
                if sdir < 0 {
                    sdir += 8;
                } else if sdir > 7 {
                    sdir -= 8;
                }
                let frame = layer.map_or(0, |l| l.frame);
                self.name.clear();
                let name = &mut self.name;
                let mut find = |scale: Scale| {
                    name.clear();
                    let _ = write!(name, "{}_{}_{}_{}", scale.prefix(), sprite.member, sdir, frame);
                    libraries.iter().find_map(|&lib| source.frame(inputs.map.name(lib), name).map(|f| (lib, f)))
                };
                let own = find(scale);
                let is_halved = own.is_none() && scale == Scale::Small;
                let Some((library, found)) = own.or_else(|| if is_halved { find(Scale::Large) } else { None }) else { continue };
                let divisor = if is_halved { 2 } else { 1 };
                let w = found.w as i32;
                let rx = if found.flip_h { w - found.reg_x as i32 } else { found.reg_x as i32 } / divisor;
                self.sprites.push(EffectSprite {
                    library,
                    frame: found,
                    x: scaled(-rx - size / 2, dx),
                    y: scaled(-(found.reg_y as i32) / divisor + if sprite.static_y { 0 } else { self.lift }, dy),
                    mirrored: found.flip_h,
                    static_y: sprite.static_y,
                    depth: resting - SPRITE_DEPTH * layers as f64 * f64::from(oz),
                    additive: sprite.ink == 33,
                    is_halved,
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "compose_tests.rs"]
mod tests;
