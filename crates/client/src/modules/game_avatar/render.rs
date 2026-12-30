use avatar::compose::{CanvasRect, Carry, Composer, EffectPose, Placed, Pose, Posture, Scale};
use avatar::effects::{AvatarTint, Effects};
use avatar::figure::FigureEntry;
use proto::messages::UnitKind;
use render::filter::MAX_AFTER;
use render::{AvatarVolume, Blend, ColorMatrix, ComposeKind, Filter, Quad};
use room::wired_effect::Look as WiredLook;
use ui::skin::Rect;

use crate::scene::chooser_highlight::ChooserHighlight;
use crate::scene::holder_highlight::compose as combined;
use crate::engine::compose::{CompositeKey, Compositions};
use crate::wired::effects::{EffectTarget, GlowScratch, GlowSource, GlowTarget, avatar_composite_alpha, glow_kind, sprite_filter};

use super::Unit;
use super::look::Wearer;
use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::scene::arrival::DEPTH_STEP;
use crate::scene::capture::PaintedAvatar;
use crate::scene::painter::Painter;
use assets::gamedata::Gamedata;

pub(super) const FRAME_MS: f64 = 82.0;
const SHADOW_LARGE_NAME: &str = "h_std_sd_1_0_0";
pub(super) const SHADOW_SMALL_NAME: &str = "sh_std_sd_1_0_0";
const SHADOW_LARGE: (f32, f32, f32) = (-17.0, -7.0, 10.0);
pub(super) const SHADOW_SMALL: (f32, f32, f32) = (-8.0, -3.0, 6.0);
pub const PLACEHOLDER_FIGURE: &str = "hd-99999-99999";
const SNOWBOARDING_EFFECT: u32 = 97;
const FREEZE_EFFECT: u32 = 218;
pub(super) const OWN_AVATAR_LIFT: f64 = 0.001;
pub(super) const PLACEHOLDER_ALPHA: f64 = 150.0 / 255.0;
const GREY_WEIGHT: f32 = 0.33;
const TO_FLOOR: f32 = 0.499;
const GREEN_TO_ALPHA: ColorMatrix =
    ColorMatrix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SpriteBounds {
    pub fn union(self, other: SpriteBounds) -> SpriteBounds {
        SpriteBounds {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn avatar(canvas: CanvasRect, parts: &[Placed]) -> Option<SpriteBounds> {
        let top = parts.iter().map(|p| p.y - canvas.y).min()?;
        let crop = top.clamp(0, (canvas.height - 1).max(0));
        Some(SpriteBounds { left: canvas.x, top: canvas.y + crop, right: canvas.x + canvas.width, bottom: canvas.y + canvas.height })
    }
}

pub struct Painting<'a> {
    pub content: &'a AvatarContent,
    pub effects: &'a Effects,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub placeholder: &'a [FigureEntry],
}

pub struct AvatarPainter<'a> {
    pub painting: Painting<'a>,
    pub painter: &'a mut Painter,
    pub scale: Scale,
    pub compositions: &'a mut Compositions,
    pub glow: &'a mut GlowScratch,
    pub image: &'a mut Vec<Quad>,
    pub wired: WiredLook,
    pub holder: bool,
    pub lift: f64,
    pub chooser: ChooserHighlight,
}

pub fn frame_counter(time_ms: f64) -> u32 {
    (time_ms / FRAME_MS) as u32
}

pub fn pose(unit: &Unit, time_ms: f64) -> Pose {
    let spin = unit.habbicon.spin_offset(time_ms);
    let (body, head) = unit.facing();
    let posture = match unit.posture.as_deref() {
        _ if let Some(action) = unit.game.and_then(|game| game.action) => Posture::Game(action),
        Some(super::POSTURE_SIT) => Posture::Sit,
        Some("lay") => Posture::Lay,
        Some(super::POSTURE_WALK) => Posture::Walk,
        _ => Posture::Stand,
    };
    Pose {
        posture,
        gesture: unit.actions.gesture(),
        dance: unit.dance,
        sign: unit.actions.sign(),
        carry: unit.carry.map(|c| Carry { item: c.item, using: c.in_use(time_ms) }),
        talk: unit.actions.talking,
        sleep: unit.game.is_none() && unit.actions.eyes_closed(),
        expression: unit.actions.expression(),
        effect: (unit.effect.id > 0).then(|| EffectPose { id: unit.effect.id, start: ((unit.effect.since_ms / FRAME_MS) as u32).saturating_sub(1) }),
        body: ((body + spin).rem_euclid(360) / 45) as u8,
        head: ((head + spin).rem_euclid(360) / 45) as u8,
        counter: frame_counter(time_ms),
        since: 0,
    }
}

impl AvatarPainter<'_> {
    pub fn paint(&mut self, composer: &mut Composer, unit: &mut Unit, at: [f32; 2], depth: f64, time_ms: f64) -> Option<SpriteBounds> {
        if matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) {
            return None;
        }
        let pose = unit.cadence.keep(pose(unit, time_ms), unit.effect.since_ms, time_ms);
        let wearer =
            if unit.blocked { Wearer::Blocked } else { Wearer::Dressed { figure: &unit.figure, gender: &unit.info.sex } };
        unit.look.refresh(composer, &mut self.painting, wearer, pose, self.scale);
        match self.scale {
            Scale::Large => self.paint_look(unit, pose.posture, at, depth),
            Scale::Small => self.paint_small(unit, pose.posture, at, depth),
        }
    }

    fn paint_look(&mut self, unit: &Unit, posture: Posture, at: [f32; 2], depth: f64) -> Option<SpriteBounds> {
        let look = &unit.look;
        let can_stand_up = unit.posture.as_deref() == Some(super::POSTURE_SIT) && unit.can_stand_up;
        let (sx, sy, sy_sitting) = if self.scale == Scale::Small { SHADOW_SMALL } else { SHADOW_LARGE };
        let shadow = if self.scale == Scale::Small { SHADOW_SMALL_NAME } else { SHADOW_LARGE_NAME };
        let mut shadow_bounds = None;
        let effect_hides_shadow = matches!(unit.effect.id, SNOWBOARDING_EFFECT | FREEZE_EFFECT);
        if (matches!(posture, Posture::Stand | Posture::Walk) || can_stand_up)
            && !effect_hides_shadow
            && let Some(lib) = self.painting.assets.peek("hh_human_body")
            && let Some((tex, _)) = lib.sprite(shadow)
        {
            let y = if can_stand_up { sy_sitting } else { sy };
            let shadow = Quad::sprite(tex, at[0] + sx, at[1] + y, false).tint(0xFFFFFF, 50).opacity(self.wired.alpha_multiplier as f32);
            self.painter.push(depth + 1.0, shadow);
            self.touch(unit, depth + 1.0, &shadow);
            let (left, top) = (sx as i32, y as i32);
            shadow_bounds = Some(SpriteBounds { left, top, right: left + tex.w as i32, bottom: top + tex.h as i32 });
        }
        let (shift_x, shift_y) = shift(unit);
        let bounds = SpriteBounds::avatar(look.composed.canvas, &look.composed.parts).map(|b| SpriteBounds {
            left: b.left + shift_x,
            top: b.top + shift_y,
            right: b.right + shift_x,
            bottom: b.bottom + shift_y,
        });
        let count = look.parts.len();
        let image_depth = depth + look.composed.depth - self.lift;
        let part_depth = DEPTH_STEP / (count + 1) as f64;
        let wired = sprite_filter(None, &self.wired.highlight);
        let filter = if self.holder { Some(crate::scene::holder_highlight::before_existing(wired)) } else { wired };
        let filter = self.chooser.over_avatar(unit.info.index, filter);
        let filter = match look.composed.tint {
            Some(tint) => Some(over_tint(filter, tint_matrix(tint))),
            None => filter,
        };
        let opacity = self.wired.alpha_multiplier * if look.is_veiled { PLACEHOLDER_ALPHA } else { 1.0 };
        let has_volume = self.compositions.avatar_volume == AvatarVolume::On && look.parts.iter().any(|part| part.garment.is_shaped);
        let composed = opacity != 1.0 || filter.is_some() || has_volume;
        let glows = glow_kind(&self.wired.highlight).is_some();
        self.image.clear();
        self.glow.clear();
        for (i, p) in look.parts.iter().enumerate() {
            let (x, y) = (p.x + shift_x, p.y + shift_y);
            let quad = Quad::sprite(p.tex, at[0] + x as f32, at[1] + y as f32, p.mirrored).tint(p.tint, p.alpha).garment(p.garment);
            let sort = image_depth + (count - i) as f64 * part_depth;
            self.touch(unit, sort, &quad);
            if glows {
                self.glow.add_source(GlowSource { tex: p.tex, x, y, flip: p.mirrored, depth: sort - depth });
            }
            if composed {
                self.image.push(quad);
            } else {
                self.painter.push(sort, quad);
            }
        }
        if composed {
            self.draw_image(unit.info.index, image_depth, opacity, filter.as_ref());
        }
        self.draw_effects(unit, at, depth);
        if glows {
            let out = GlowTarget {
                painter: self.painter,
                compositions: self.compositions,
                target: EffectTarget::Unit(unit.info.index),
                at,
                depth,
            };
            self.glow.finish_with_alpha(out, &self.wired, avatar_composite_alpha(&self.wired));
        }
        match (bounds, shadow_bounds) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        }
    }

    pub(super) fn draw_effects(&mut self, unit: &Unit, at: [f32; 2], depth: f64) {
        let base_y = (unit.base_y * self.scale.size() as f64 / 2.0) as i32;
        for s in &unit.look.effects {
            let y = s.y + if s.static_y { base_y } else { 0 };
            let blend = if s.additive { Blend::Add } else { Blend::Normal };
            let sprite = Quad::sprite(s.tex, at[0] + s.x as f32, at[1] + y as f32, false);
            let sprite = if s.is_halved { sprite.scaled(f32::from(s.tex.w / 2), f32::from(s.tex.h / 2)) } else { sprite };
            let quad = sprite
                .blend(blend)
                .opacity(self.wired.alpha_multiplier as f32);
            self.painter.push(depth + s.depth, quad);
            if !self.wired.click_through {
                self.painter.hit_only_to_drag(depth + s.depth, Target::Unit(unit.info.index), &quad);
            }
        }
    }

    pub(super) fn touch(&mut self, unit: &Unit, sort: f64, quad: &Quad) {
        if !self.wired.click_through {
            self.painter.hit(sort, Target::Unit(unit.info.index), quad);
        }
    }

    fn draw_image(&mut self, index: i32, depth: f64, opacity: f64, filter: Option<&Filter>) {
        let Some(first) = self.image.first() else { return };
        let (mut left, mut top, mut right, mut bottom) = (first.origin[0], first.origin[1], first.origin[0], first.origin[1]);
        for q in self.image.iter() {
            left = left.min(q.origin[0]);
            top = top.min(q.origin[1]);
            right = right.max(q.origin[0] + q.axis_x[0]);
            bottom = bottom.max(q.origin[1] + q.axis_y[1]);
        }
        for q in self.image.iter_mut() {
            q.origin = [q.origin[0] - left, q.origin[1] - top];
        }
        let size = ((right - left) as u32, (bottom - top) as u32);
        let key = CompositeKey(EffectTarget::Unit(index));
        let tex = self.compositions.request(key, size, ComposeKind::Image, self.image);
        self.painter.push_filtered(depth, Quad::sprite(tex, left, top, false).opacity(opacity as f32), filter);
    }
}

fn shift(unit: &Unit) -> (i32, i32) {
    if unit.can_stand_up { (0, 0) } else { unit.look.composed.shift }
}

pub fn painted(unit: &Unit, at: [f32; 2], depth: f64, lift: f64, wired: &WiredLook) -> PaintedAvatar {
    let composed = &unit.look.composed;
    let (shift, canvas) = (shift(unit), composed.canvas);
    let top = composed.parts.iter().map(|p| p.y - canvas.y).min().unwrap_or(0).clamp(0, (canvas.height - 1).max(0));
    let gradient = composed.tint.filter(AvatarTint::grayscale);
    let shaded = |part: &Placed| Placed { tint: gradient.map_or(part.tint, |tint| Some(tint.darkest())), ..*part };
    PaintedAvatar {
        index: unit.info.index,
        at,
        depth,
        canvas: Rect::new(canvas.x + shift.0, canvas.y + shift.1 + top, canvas.width, canvas.height - top),
        shift,
        lift: composed.lift,
        base_y: (unit.base_y * f64::from(Scale::Large.size()) / 2.0) as i32,
        alpha: wired.alpha_multiplier,
        image_depth: composed.depth - lift,
        parts: composed.parts.iter().map(shaded).collect(),
        sprites: composed.sprites.clone(),
    }
}

pub fn tint_matrix(tint: AvatarTint) -> ColorMatrix {
    if !tint.grayscale() {
        return GREEN_TO_ALPHA;
    }
    let mut matrix = [0.0; 20];
    for (row, (from, to)) in tint.channels().into_iter().enumerate() {
        let slope = (to - from) as f32 / 255.0;
        matrix[row * 5..row * 5 + 3].fill(slope * GREY_WEIGHT);
        matrix[row * 5 + 4] = from as f32 + slope - TO_FLOOR;
    }
    matrix[18] = 1.0;
    ColorMatrix(matrix)
}

pub fn over_tint(filter: Option<Filter>, tint: ColorMatrix) -> Filter {
    match filter {
        None => Filter { before: Some(tint), glow: None, after: [None; MAX_AFTER] },
        Some(f) => Filter { before: Some(f.before.map_or(tint, |matrix| combined(&tint, &matrix))), ..f },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(matrix: ColorMatrix, color: [f32; 4]) -> [i32; 4] {
        [0, 1, 2, 3].map(|row| {
            let m = &matrix.0[row * 5..row * 5 + 5];
            ((0..4).map(|i| m[i] * color[i]).sum::<f32>() + m[4]).round().clamp(0.0, 255.0) as i32
        })
    }

    #[test]
    fn the_brightness_of_a_tinted_avatar_picks_a_colour_between_two() {
        let hologram = AvatarTint { ink: 8, foreground: 0x00FF00, background: 0x003300 };
        let matrix = tint_matrix(hologram);
        assert_eq!(apply(matrix, [0.0, 0.0, 0.0, 255.0]), [0, 51, 0, 255]);
        assert_eq!(apply(matrix, [100.0, 100.0, 100.0, 128.0]), [0, 131, 0, 128]);
        assert_eq!(hologram.darkest(), 0x003300);
    }

    #[test]
    fn filters_apply_after_the_tint() {
        let ghost = AvatarTint { ink: 37, foreground: 0xFFFF_FFFF, background: 0x6600_0000 };
        let red_from_alpha = ColorMatrix([0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 7.0]);
        let filter = Filter { before: Some(red_from_alpha), glow: None, after: [None; MAX_AFTER] };
        let both = over_tint(Some(filter), tint_matrix(ghost)).before.unwrap();
        assert_eq!(apply(both, [10.0, 90.0, 30.0, 255.0]), [90, 90, 30, 97]);
    }
}
