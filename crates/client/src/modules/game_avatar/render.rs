use avatar::compose::{CanvasRect, Carry, Composer, EffectPose, Placed, Pose, Posture, Scale};
use avatar::effects::Effects;
use avatar::figure::FigureEntry;
use proto::messages::UnitKind;
use render::filter::MAX_AFTER;
use render::{Blend, ColorMatrix, ComposeKind, Filter, Quad};
use room::wired_effect::Look as WiredLook;
use ui::skin::Rect;

use crate::scene::chooser_highlight::ChooserHighlight;
use crate::engine::compose::{CompositeKey, Compositions, Purpose};
use crate::wired::effects::{EffectTarget, GlowScratch, GlowSource, GlowTarget, avatar_composite_alpha, glow_kind, sprite_filter};

use super::Unit;
use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::imaging::portrait::StoreSource;
use crate::scene::capture::PaintedAvatar;
use crate::scene::painter::Painter;
use assets::gamedata::Gamedata;

const FRAME_MS: f64 = 82.0;
const SHADOW_LARGE_NAME: &str = "h_std_sd_1_0_0";
const SHADOW_SMALL_NAME: &str = "sh_std_sd_1_0_0";
const SHADOW_LARGE: (f32, f32, f32) = (-17.0, -7.0, 10.0);
const SHADOW_SMALL: (f32, f32, f32) = (-8.0, -3.0, 6.0);
pub const PLACEHOLDER_FIGURE: &str = "hd-99999-99999";
const SNOWBOARDING_EFFECT: u32 = 97;
const FREEZE_EFFECT: u32 = 218;
const RESERVED_SPRITES: f64 = 2.0;
const SPRITE_DEPTH: f64 = 0.001;
const GHOST_INK: i32 = 37;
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

pub struct AvatarPainter<'a> {
    pub content: &'a AvatarContent,
    pub effects: &'a Effects,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub scale: Scale,
    pub placeholder: &'a [FigureEntry],
    pub compositions: &'a mut Compositions,
    pub glow: &'a mut GlowScratch,
    pub image: &'a mut Vec<Quad>,
    pub wired: WiredLook,
    pub holder: bool,
    pub chooser: ChooserHighlight,
}

pub fn pose(unit: &Unit, time_ms: f64) -> Pose {
    let spin = unit.habbicon.spin_offset(time_ms);
    let posture = match unit.posture.as_deref() {
        Some("sit") => Posture::Sit,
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
        sleep: unit.actions.eyes_closed(),
        expression: unit.actions.expression(),
        effect: (unit.effect.id > 0).then(|| EffectPose { id: unit.effect.id, start: (unit.effect.since_ms / FRAME_MS) as u32 }),
        body: ((unit.body + spin).rem_euclid(360) / 45) as u8,
        head: ((unit.head + spin).rem_euclid(360) / 45) as u8,
        counter: (time_ms / FRAME_MS) as u32,
    }
}

impl AvatarPainter<'_> {
    pub fn paint(
        &mut self,
        composer: &mut Composer,
        parts: &mut Vec<Placed>,
        unit: &Unit,
        at: [f32; 2],
        depth: f64,
        time_ms: f64,
    ) -> Option<SpriteBounds> {
        if matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) {
            return None;
        }
        let pose = pose(unit, time_ms);
        self.compose(composer, &unit.figure, pose, parts);
        if parts.is_empty() {
            let placeholder = self.placeholder;
            self.compose(composer, placeholder, pose, parts);
        }
        let can_stand_up = unit.posture.as_deref() == Some("sit") && unit.can_stand_up;
        let (sx, sy, sy_sitting) = if self.scale == Scale::Small { SHADOW_SMALL } else { SHADOW_LARGE };
        let shadow = if self.scale == Scale::Small { SHADOW_SMALL_NAME } else { SHADOW_LARGE_NAME };
        let mut shadow_bounds = None;
        let effect_hides_shadow = matches!(unit.effect.id, SNOWBOARDING_EFFECT | FREEZE_EFFECT);
        if (matches!(pose.posture, Posture::Stand | Posture::Walk) || can_stand_up)
            && !effect_hides_shadow
            && let Some(lib) = self.assets.peek("hh_human_body")
            && let Some((tex, _)) = lib.sprite(shadow)
        {
            let y = if can_stand_up { sy_sitting } else { sy };
            let shadow = Quad::sprite(tex, at[0] + sx, at[1] + y, false).tint(0xFFFFFF, 50).opacity(self.wired.alpha_multiplier as f32);
            self.painter.push(depth + 1.0, shadow);
            let (left, top) = (sx as i32, y as i32);
            shadow_bounds = Some(SpriteBounds { left, top, right: left + tex.w as i32, bottom: top + tex.h as i32 });
        }
        let (shift_x, shift_y) = if unit.can_stand_up { (0, 0) } else { composer.avatar_shift() };
        for p in parts.iter_mut() {
            p.x += shift_x;
            p.y += shift_y;
        }
        let mut canvas = composer.canvas();
        canvas.x += shift_x;
        canvas.y += shift_y;
        let bounds = SpriteBounds::avatar(canvas, parts);
        let map = &self.content.map;
        let count = parts.len();
        let ghost = composer.tint().filter(|t| t.ink == GHOST_INK).map(|_| GREEN_TO_ALPHA);
        let wired = sprite_filter(None, &self.wired.highlight);
        let filter = with_ghost(if self.holder { Some(crate::scene::holder_highlight::before_existing(wired)) } else { wired }, ghost);
        let filter = self.chooser.over_avatar(unit.info.index, filter);
        let composed = self.wired.alpha_multiplier != 1.0 || filter.is_some();
        let glows = glow_kind(&self.wired.highlight).is_some();
        self.image.clear();
        self.glow.clear();
        for (i, p) in parts.iter().enumerate() {
            let Some(p) = p.clipped(canvas) else { continue };
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let quad = Quad::sprite(tex, at[0] + p.x as f32, at[1] + p.y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), p.alpha);
            let sort = depth - 0.01 + (count - i) as f64 * 1e-7;
            if !self.wired.click_through {
                self.painter.hit(sort, Target::Unit(unit.info.index), &quad);
            }
            if glows {
                self.glow.add_source(GlowSource { tex, x: p.x, y: p.y, flip: p.mirrored, depth: sort - depth });
            }
            if composed {
                self.image.push(quad);
            } else {
                self.painter.push(sort, quad);
            }
        }
        if composed {
            self.draw_image(unit.info.index, depth, filter.as_ref());
        }
        self.draw_effect_sprites(composer, unit, at, depth);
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

    fn draw_effect_sprites(&mut self, composer: &Composer, unit: &Unit, at: [f32; 2], depth: f64) {
        let sprites = composer.sprites();
        let count = RESERVED_SPRITES + sprites.len() as f64;
        let base_y = (unit.base_y * self.scale.size() as f64 / 2.0) as i32;
        for s in sprites {
            let Some(sheet) = self.assets.peek(self.content.map.name(s.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(s.frame.x, s.frame.y, s.frame.w, s.frame.h) else { continue };
            let y = s.y + if s.static_y { base_y } else { 0 };
            let blend = if s.additive { Blend::Add } else { Blend::Normal };
            let quad = Quad::sprite(tex, at[0] + s.x as f32, at[1] + y as f32, s.mirrored)
                .blend(blend)
                .opacity(self.wired.alpha_multiplier as f32);
            self.painter.push(depth - 0.01 - SPRITE_DEPTH * count * s.dz as f64, quad);
        }
    }

    fn draw_image(&mut self, index: i32, depth: f64, filter: Option<&Filter>) {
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
        let key = CompositeKey { target: EffectTarget::Unit(index), purpose: Purpose::Image };
        let tex = self.compositions.request(key, size, ComposeKind::Image, self.image);
        let quad = Quad::sprite(tex, left, top, false).opacity(self.wired.alpha_multiplier as f32);
        self.painter.push_filtered(depth - 0.01, quad, filter);
    }

    fn compose(&mut self, composer: &mut Composer, figure: &[FigureEntry], pose: Pose, parts: &mut Vec<Placed>) {
        let inputs = self.content.inputs_with(self.effects);
        let (gamedata, map) = (self.gamedata, &self.content.map);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, pose, |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        composer.compose_scaled(&inputs, &StoreSource(self.assets), figure, pose, self.scale, parts);
    }
}

pub fn painted(composer: &Composer, parts: &[Placed], unit: &Unit, at: [f32; 2], depth: f64, wired: &WiredLook) -> PaintedAvatar {
    let shift = if unit.can_stand_up { (0, 0) } else { composer.avatar_shift() };
    let canvas = composer.canvas();
    let mut shown = CanvasRect { x: canvas.x + shift.0, y: canvas.y + shift.1, ..canvas };
    let top = parts.iter().map(|p| p.y - shown.y).min().unwrap_or(0).clamp(0, (canvas.height - 1).max(0));
    (shown.y, shown.height) = (shown.y + top, shown.height - top);
    PaintedAvatar {
        index: unit.info.index,
        at,
        depth,
        canvas: Rect::new(shown.x, shown.y, shown.width, shown.height),
        shift,
        lift: composer.posture_offset(),
        base_y: (unit.base_y * f64::from(Scale::Large.size()) / 2.0) as i32,
        alpha: wired.alpha_multiplier,
        parts: parts.to_vec(),
        sprites: composer.sprites().to_vec(),
    }
}

fn with_ghost(filter: Option<Filter>, ghost: Option<ColorMatrix>) -> Option<Filter> {
    let Some(ghost) = ghost else { return filter };
    match filter {
        None => Some(Filter { before: Some(ghost), glow: None, after: [None; MAX_AFTER] }),
        Some(mut f) => {
            match f.after.iter_mut().find(|slot| slot.is_none()) {
                Some(slot) => *slot = Some(ghost),
                None => f.before = Some(ghost),
            }
            Some(f)
        }
    }
}
