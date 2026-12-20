use std::hash::{Hash, Hasher};

use render::{ColorMatrix, ComposeKind, Filter, GlowFilter, Quad, TexRect};
use ui::bitmap::BitmapFit;
use ui::skin::Rect;

use crate::engine::compose::{Compositions, ImageKey};

const DURATION_MS: f64 = 500.0;
const TICK_MS: f64 = 1000.0 / 60.0;
const PENDING_MAX_WAIT_MS: f64 = 5000.0;
const GLOW_MAX_ALPHA: f64 = 0.7;
const INNER_GLOW_MAX_ALPHA: f64 = 0.22;
const COLOR_MATRIX_MIX_MAX: f64 = 0.48;
const COLOR_MATRIX_OFFSET_MAX: f64 = 80.0;
const VISIBLE_STRENGTH: f64 = 0.001;
const PADDING: i32 = 10;
const TICK_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Pending,
    Strength(u32, f64),
    Done,
}

pub struct GlowImage<'a> {
    pub badge: &'a str,
    pub tex: TexRect,
    pub node: &'a ui::layout::Node,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BadgeGlow {
    color: u32,
    requested_ms: f64,
    started_ms: Option<f64>,
}

fn repeat_count() -> u32 {
    ((DURATION_MS / TICK_MS).trunc() as u32).max(1)
}

fn ease(count: u32, repeat: u32) -> f64 {
    let s = count as f64 / repeat as f64;
    let o = -(s * 1.75 - 0.7) * (s * 1.75 - 0.7) + 1.0;
    o.clamp(0.0, 1.0)
}

impl BadgeGlow {
    pub fn new(color: u32, now_ms: f64) -> Self {
        Self { color: color & 0xFF_FFFF, requested_ms: now_ms, started_ms: None }
    }

    pub fn phase(&mut self, now_ms: f64, loaded: bool) -> Phase {
        let started = match self.started_ms {
            Some(started) => started,
            None if loaded => *self.started_ms.insert(now_ms),
            None if now_ms - self.requested_ms >= PENDING_MAX_WAIT_MS => return Phase::Done,
            None => return Phase::Pending,
        };
        let repeat = repeat_count();
        let count = ((now_ms - started) / TICK_MS + TICK_EPSILON).floor().max(0.0) as u32;
        match count {
            0 => Phase::Strength(0, 0.0),
            c if c >= repeat => Phase::Done,
            c => Phase::Strength(c, ease(c, repeat)),
        }
    }

    pub fn filters(&self, strength: f64) -> ([Option<GlowFilter>; 2], ColorMatrix) {
        let t = strength;
        let outer = GlowFilter {
            color: self.color,
            alpha: GLOW_MAX_ALPHA * t,
            blur_x: 4.0 + t * 4.0,
            blur_y: 4.0 + t * 4.0,
            strength: 1.0 + t * 1.2,
            quality: 2,
            inner: false,
            knockout: false,
        };
        let inner = GlowFilter {
            color: self.color,
            alpha: INNER_GLOW_MAX_ALPHA * t,
            blur_x: 2.0 + t * 2.0,
            blur_y: 2.0 + t * 2.0,
            strength: 0.8 + t * 0.6,
            quality: 1,
            inner: true,
            knockout: false,
        };
        ([Some(outer), Some(inner)], self.tint(t))
    }

    fn tint(&self, t: f64) -> ColorMatrix {
        let channel = |shift: u32| ((self.color >> shift) & 255) as f64 / 255.0;
        let (r, g, b) = (channel(16), channel(8), channel(0));
        let o = COLOR_MATRIX_MIX_MAX * t;
        let d = o * 0.05;
        let c = COLOR_MATRIX_OFFSET_MAX * t;
        let m = [
            1.0 - o + o * r, d * g, d * b, 0.0, r * c,
            d * r, 1.0 - o + o * g, d * b, 0.0, g * c,
            d * r, d * g, 1.0 - o + o * b, 0.0, b * c,
            0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        ColorMatrix(m.map(|v| v as f32))
    }

    pub fn quads(&self, image: GlowImage, (count, strength): (u32, f64), compositions: &mut Compositions, list: &mut render::DrawList, out: &mut Vec<Quad>) {
        let GlowImage { badge, tex, node } = image;
        out.clear();
        if strength <= VISIBLE_STRENGTH {
            return;
        }
        let Some(place) = BitmapFit::from_node(node).place((u32::from(tex.w), u32::from(tex.h)), Rect::new(0, 0, node.rect.w, node.rect.h)) else {
            return;
        };
        let (filters, tint) = self.filters(strength);
        let mut h = ahash::AHasher::default();
        (badge, self.color, count).hash(&mut h);
        let size = (u32::from(tex.w) + 2 * PADDING as u32, u32::from(tex.h) + 2 * PADDING as u32);
        let source = Quad::sprite(tex, PADDING as f32, PADDING as f32, false);
        let image = compositions.request_image(ImageKey(h.finish()), size, ComposeKind::Filters(filters), &[source]);
        let filter = list.filter(&Filter { before: None, glow: None, after: [Some(tint), None, None, None] });
        out.push(Quad::sprite(image, place.x - PADDING as f32, place.y - PADDING as f32, false).filter(Some(filter)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_waits_for_its_image_then_runs_one_half_second_curve() {
        let mut glow = BadgeGlow::new(0xFF12_3456, 0.0);
        assert_eq!(glow.phase(100.0, false), Phase::Pending);
        assert_eq!(glow.phase(200.0, true), Phase::Strength(0, 0.0));
        let Phase::Strength(1, first) = glow.phase(200.0 + TICK_MS, true) else { panic!() };
        assert!((first - 0.5908).abs() < 0.001);
        let Phase::Strength(12, peak) = glow.phase(200.0 + 12.5 * TICK_MS, true) else { panic!() };
        assert!(peak > 0.99);
        assert_eq!(glow.phase(200.0 + 29.0 * TICK_MS, true), Phase::Done);
    }

    #[test]
    fn a_badge_image_that_never_arrives_cancels_the_glow() {
        let mut glow = BadgeGlow::new(0x00FF00, 0.0);
        assert_eq!(glow.phase(4999.0, false), Phase::Pending);
        assert_eq!(glow.phase(5000.0, false), Phase::Done);
    }

    #[test]
    fn full_strength_uses_the_reference_filters() {
        let glow = BadgeGlow::new(0xFF0000, 0.0);
        let ([outer, inner], tint) = glow.filters(1.0);
        let (outer, inner) = (outer.unwrap(), inner.unwrap());
        assert_eq!((outer.blur_x, outer.strength, outer.quality, outer.inner), (8.0, 2.2, 2, false));
        assert_eq!((inner.blur_x, inner.alpha, inner.quality, inner.inner), (4.0, 0.22, 1, true));
        assert!((tint.0[0] - 1.0).abs() < 1e-6 && (tint.0[4] - 80.0).abs() < 1e-4 && tint.0[9] == 0.0);
        assert!((tint.0[6] - 0.52).abs() < 1e-6);
    }
}
