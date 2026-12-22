use render::{Quad, TexRect};

use super::Units;
use super::stage::{Spot, Stage};
use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::habbicons::bitmap::{OUTLINE_THICKNESS, SHADOW_PADDING};
use crate::habbicons::library::{Library, Runtime, Step};
use crate::habbicons::sections::seeded_color;
use crate::habbicons::{ImageKey, Source, Variant};
use crate::scene::painter::{Owner, Painter};
use crate::scene::stacked_additions::{StackY, StackedAdditions};

const VISIBLE_MS: f64 = 3000.0;
const INTRO_MS: f64 = 180.0;
const INTRO_OFFSET: f64 = 12.0;
const FADE_IN_MS: f64 = 150.0;
const FADE_OUT_MS: f64 = 350.0;
const BACKGROUND_VISIBLE_MS: f64 = VISIBLE_MS + 350.0;
const BACKGROUND_FADE_OUT_MS: f64 = FADE_OUT_MS + 180.0;
const VARIABLE_MS: f64 = 6000.0;
const LARGE_OFFSET_X: i32 = -20;
const SMALL_OFFSET_X: i32 = -10;
const LARGE_STACK_BOTTOM: i32 = -86;
const SMALL_STACK_BOTTOM: i32 = -45;
const RELATIVE_DEPTH: f64 = -0.2;
const SPINNING_DUCK: &str = "duck_spinning";
const SPIN_MS: f64 = 3200.0;
const SPIN_STEP_MS: f64 = 100.0;
const SPIN_STEP_DEGREES: i32 = -45;
const PADDING: i32 = (OUTLINE_THICKNESS + SHADOW_PADDING) as i32;
const LAYER_DEPTH: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HabbiconUse {
    pub id: i32,
    pub start_ms: f64,
    mirrored: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HabbiconState {
    pub current: Option<HabbiconUse>,
    spin: Option<f64>,
    stack: StackY,
}

pub fn facing(body_degrees: i32) -> i8 {
    match (body_degrees.rem_euclid(360) / 45).rem_euclid(8) {
        0..=2 => 1,
        4..=6 => -1,
        _ => 0,
    }
}

impl HabbiconState {
    pub fn trigger(&mut self, id: i32, now: f64, name_key: Option<&str>) {
        self.current = Some(HabbiconUse { id, start_ms: now, mirrored: None });
        self.spin = (name_key == Some(SPINNING_DUCK)).then_some(now);
        self.stack = StackY::default();
    }

    pub fn tick(&mut self, now: f64) {
        if self.current.is_some_and(|c| now > c.start_ms + VARIABLE_MS) {
            *self = Self::default();
        }
        if self.spin.is_some_and(|start| now >= start + SPIN_MS) {
            self.spin = None;
        }
    }

    pub fn spin_offset(&self, now: f64) -> i32 {
        match self.spin {
            Some(start) if now < start + SPIN_MS => (((now - start) / SPIN_STEP_MS).trunc() as i32 * SPIN_STEP_DEGREES) % 360,
            _ => 0,
        }
    }

    fn mirrored(&mut self, library: &Library, body_degrees: i32) -> bool {
        let current = self.current.as_mut().expect("active habbicon");
        *current.mirrored.get_or_insert_with(|| {
            let (avatar, icon) = (facing(body_degrees), library.direction(current.id));
            avatar != 0 && icon != 0 && avatar != icon
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Timing {
    icon_end: f64,
    fade_start: f64,
    background_fade_start: f64,
    background_end: f64,
}

fn timing(start: f64) -> Timing {
    let icon_end = start + VISIBLE_MS.max(FADE_IN_MS + FADE_OUT_MS);
    let background_end = start + BACKGROUND_VISIBLE_MS.max(FADE_IN_MS + BACKGROUND_FADE_OUT_MS);
    Timing { icon_end, fade_start: icon_end - FADE_OUT_MS, background_fade_start: background_end - BACKGROUND_FADE_OUT_MS, background_end }
}

fn ramp(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

fn icon_alpha(start: f64, t: &Timing, now: f64) -> u8 {
    if now >= t.icon_end {
        return 0;
    }
    let fade_in = ramp((now - start) / FADE_IN_MS);
    let fade_out = if now < t.fade_start { 1.0 } else { 1.0 - ramp((now - t.fade_start) / FADE_OUT_MS) };
    (255.0 * fade_in.min(fade_out)).round() as u8
}

fn background_alpha(start: f64, t: &Timing, now: f64) -> u8 {
    let fade_in = ramp((now - start) / FADE_IN_MS);
    let fade_out = if now < t.background_fade_start { 1.0 } else { 1.0 - ramp((now - t.background_fade_start) / BACKGROUND_FADE_OUT_MS) };
    (255.0 * fade_in.min(fade_out)).round() as u8
}

fn intro_offset(elapsed: f64) -> i32 {
    ((1.0 - ramp(elapsed / INTRO_MS)) * INTRO_OFFSET).round() as i32
}

fn step_at(steps: &[Step], animated: bool, elapsed: f64) -> Option<Step> {
    match steps {
        [] => None,
        [only] => Some(*only),
        _ => {
            let total: f64 = steps.iter().map(|s| s.duration_ms.max(1) as f64).sum();
            let mut at = elapsed;
            if animated {
                at %= total;
            } else if at >= total {
                return steps.last().copied();
            }
            let mut sum = 0.0;
            for step in steps {
                sum += step.duration_ms.max(1) as f64;
                if at < sum {
                    return Some(*step);
                }
            }
            steps.last().copied()
        }
    }
}

pub struct Bubble<'a> {
    pub library: &'a mut Library,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub white: TexRect,
    pub small: bool,
}

pub struct Stance<'a> {
    pub body_degrees: i32,
    pub posture: Option<&'a str>,
    pub stack_target: f64,
}

pub fn paint_all(units: &mut Units, stage: &Stage, stacked: &StackedAdditions, bubble: &mut Bubble) {
    for unit in units.map.values_mut().filter(|unit| unit.habbicon.current.is_some()) {
        let Some(spot) = stage.unit(unit) else { continue };
        bubble.painter.set_light(spot.light);
        bubble.painter.set_owner(Some(Owner::Object(Target::Unit(unit.info.index))));
        let stance = Stance {
            body_degrees: unit.body + unit.habbicon.spin_offset(stage.time_ms),
            posture: unit.posture.as_deref(),
            stack_target: stacked.above_variable_fx(unit.info.index),
        };
        bubble.paint(&mut unit.habbicon, stance, spot, stage.time_ms);
    }
    bubble.painter.set_light(0);
    bubble.painter.set_owner(None);
}

impl Bubble<'_> {
    pub fn paint(&mut self, state: &mut HabbiconState, stance: Stance, spot: Spot, now: f64) {
        let Stance { body_degrees, posture, stack_target } = stance;
        let Spot { at, depth, .. } = spot;
        let Some(current) = state.current else { return };
        let t = timing(current.start_ms);
        if now >= t.icon_end.max(t.background_end) {
            return;
        }
        let elapsed = now - current.start_ms;
        let (icon, background) = (icon_alpha(current.start_ms, &t, now), background_alpha(current.start_ms, &t, now));
        if icon.max(background) == 0 {
            return;
        }
        let unit = if self.small { 32 } else { 64 };
        let mut bottom = if self.small { SMALL_STACK_BOTTOM } else { LARGE_STACK_BOTTOM };
        match posture {
            Some("sit") => bottom += unit / 2,
            Some("lay") => bottom += unit,
            _ => {}
        }
        let offset_x = if self.small { SMALL_OFFSET_X } else { LARGE_OFFSET_X };
        let stacked = state.stack.place(stack_target, now);
        let top_of = |height: i32| at[1] + (bottom + stacked + intro_offset(elapsed) - height) as f32;
        let sort = depth + RELATIVE_DEPTH;
        let runtime = self.library.runtime(current.id);
        let Some(runtime) = runtime else {
            self.fallback(current.id, at[0] + offset_x as f32, top_of(if self.small { 20 } else { 40 }), sort);
            return;
        };
        let mirrored = state.mirrored(self.library, body_degrees);
        let source = self.source(current.id, &runtime, elapsed);
        let small = self.small;
        let key = |variant| ImageKey::Habbicon { id: current.id, source, variant };
        let image = self.library.image(self.assets, key(if small { Variant::Small } else { Variant::Full }));
        let outline = self.library.image(self.assets, key(Variant::Outline { small, mirrored }));
        let shadow = self.library.image(self.assets, key(Variant::Shadow { small, mirrored }));
        let (Some(image), Some(outline), Some(shadow)) = (image, outline, shadow) else {
            return;
        };
        let width = image.w as i32 + 2 * PADDING;
        let height = image.h as i32 + 2 * PADDING;
        let base = if small { ((runtime.base.0 as f64 * 0.5).round() as i32).max(1) } else { runtime.base.0.max(1) };
        let x = at[0] + (offset_x + ((base - width) as f64 * 0.5).round() as i32) as f32;
        let y = top_of(height);
        let pad = SHADOW_PADDING as f32;
        let layers = [(shadow, 0.0, background, false), (outline, pad, background, false), (image, PADDING as f32, icon, mirrored)];
        for (i, (tex, inset, alpha, flip)) in layers.into_iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            let quad = Quad::sprite(tex, x + inset, y + inset, flip).tint(0xFFFFFF, alpha);
            self.painter.push(sort - i as f64 * LAYER_DEPTH, quad);
        }
    }

    fn source(&self, id: i32, runtime: &Runtime, elapsed: f64) -> Source {
        if !runtime.animated {
            return Source::Preview;
        }
        let steps = self.library.steps(id, true);
        let frame = step_at(steps, runtime.animated, elapsed).map_or(0, |s| s.source_frame).min(runtime.frames.saturating_sub(1));
        Source::Animation(frame)
    }

    fn fallback(&mut self, id: i32, x: f32, y: f32, sort: f64) {
        let size = if self.small { 20 } else { 40 };
        let outer = (size / 8).max(2);
        let inner = (size / 4).max(1);
        let color = seeded_color(id.wrapping_mul(37));
        for (i, (inset, rgb)) in [(outer, color), (inner, 0xFFFFFF)].into_iter().enumerate() {
            let side = (size - 2 * inset) as f32;
            let quad = Quad::sprite(self.white, x + inset as f32, y + inset as f32, false).scaled(side, side).tint(rgb, 255);
            self.painter.push(sort - i as f64 * LAYER_DEPTH, quad);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubble_fades_in_holds_and_fades_out() {
        let t = timing(0.0);
        assert_eq!((t.icon_end, t.fade_start, t.background_end, t.background_fade_start), (3000.0, 2650.0, 3350.0, 2820.0));
        assert_eq!(icon_alpha(0.0, &t, 75.0), 128);
        assert_eq!(icon_alpha(0.0, &t, 1000.0), 255);
        assert_eq!(icon_alpha(0.0, &t, 3000.0), 0);
        assert_eq!(background_alpha(0.0, &t, 3000.0), 168);
        assert_eq!((intro_offset(0.0), intro_offset(90.0), intro_offset(500.0)), (12, 6, 0));
    }

    #[test]
    fn spin_turns_the_avatar_and_facing_follows_the_body() {
        let mut state = HabbiconState::default();
        state.trigger(5, 0.0, Some(SPINNING_DUCK));
        assert_eq!((state.spin_offset(50.0), state.spin_offset(250.0), state.spin_offset(3300.0)), (0, -90, 0));
        assert_eq!((facing(90), facing(225), facing(135)), (1, -1, 0));
        state.tick(6001.0);
        assert!(state.current.is_none());
    }

    #[test]
    fn steps_loop_when_animated() {
        let steps = [Step { source_frame: 0, duration_ms: 100 }, Step { source_frame: 1, duration_ms: 100 }];
        assert_eq!(step_at(&steps, true, 250.0).map(|s| s.source_frame), Some(0));
        assert_eq!(step_at(&steps, false, 250.0).map(|s| s.source_frame), Some(1));
    }
}
