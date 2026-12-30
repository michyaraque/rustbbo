use std::fmt::Write;

use assets::library::AssetFrame;

use super::active::Active;
use super::parts::{Container, Frames};
use super::{AssetSource, CanvasRect, Composer, Inputs, Placed, Request};
use crate::actions::ActionId;
use crate::data::{BodyPart, Geometry, Scale, is_flipped, keeps_direction_when_flipped};
use crate::effects::{EffectRef, LayerKind};
use crate::figure::{FigureEntry, LibraryId};
use crate::geometry::Canvas;
use crate::kind;
use crate::kind::PartKind;
use crate::param::Param;
use crate::pose::{HOLD, Posture};

const PICTURE_LEFT: i32 = 33;
const PICTURE_LAY: i32 = 53;
const PICTURE_FLIP: i32 = 65;
const STANDING_DEPTH: f64 = -0.01;
const LAYING_DEPTH: f64 = -0.409;
const FALLEN_SHIFT: (i32, i32) = (20, 32);

#[derive(Clone, Copy)]
pub(super) struct Drawn {
    kind: PartKind,
    library: LibraryId,
    laid: bool,
    frame: AssetFrame,
    reg: (i32, i32),
    exception: bool,
    tint: Option<u32>,
    alpha: u8,
}

#[derive(Clone, Copy)]
struct Target {
    scale: Scale,
    canvas: Canvas,
    origin: (i32, i32),
}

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

#[derive(Default)]
pub(super) struct Assigned {
    pub(super) main: Option<ActionId>,
    turning: Option<(EffectRef, Active)>,
}

impl Composer {
    pub(super) fn assign_actions(&mut self, inputs: &Inputs) -> Assigned {
        self.assigned = [None; 11];
        let mut assigned = Assigned::default();
        self.period = 1;
        for i in 0..self.actions.len() {
            let def = inputs.actions.def(self.actions[i].action);
            self.period = self.period.max(inputs.animations.period(&def.id));
            if def.apd.is_empty() {
                continue;
            }
            if def.main {
                assigned.main = Some(self.actions[i].action);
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
                    assigned.turning = Some((found, self.actions[i]));
                }
                if anim.avatar.is_some() {
                    self.tint = anim.avatar;
                }
            }
        }
        assigned
    }

    pub(super) fn compose_parts(&mut self, inputs: &Inputs, source: &impl AssetSource, request: Request, out: &mut Vec<Placed>) {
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
        let Assigned { main, turning } = self.assign_actions(inputs);
        let Some(main) = main.or(default) else { return };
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
            let ox = found.reg_x as i32;
            let ox =
                if exception { ox + if self.is_halved { 2 * Scale::Small.exception_shift() } else { scale.exception_shift() } } else { ox };
            let laid = apd == "lay";
            self.drawn.push(Drawn {
                kind: c.kind,
                library,
                laid,
                frame: found,
                reg: (ox, found.reg_y as i32),
                exception,
                tint: c.tint,
                alpha: c.alpha,
            });
        }
        if self.drawn.is_empty() {
            return;
        }
        let shift_x =
            if flipped && apd != "lay" { if self.is_halved { 2 * Scale::Small.flip_shift() } else { scale.flip_shift() } } else { 0 };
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
                kind: d.kind,
                library: d.library,
                frame: d.frame,
                x: room_x + px + x,
                y: room_y + py - top - d.reg.1,
                mirrored: flipped != d.exception,
                tint: d.tint,
                alpha: d.alpha,
                picture: (picture_x + offset.0, offset.1 - d.reg.1),
            });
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
}
