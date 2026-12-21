use std::f64::consts::PI;

use render::{DrawList, Quad, TexRect};

use super::effects::{Effect, EffectKind};
use crate::windows::shapes;

const VIGNETTE_RATIO: f64 = 0.24;
const BOLT_INSET: f64 = 12.0;
const BOLT_STEP: usize = 24;
const BOLT_WIDTH: f32 = 2.0;
const BOLT_REACH: f64 = 10.0;
const BOLT_COLOR: u32 = 12_975_103;
const BLUR_PIXELS: f64 = 20.0;

pub struct Overlay<'a> {
    pub out: &'a mut DrawList,
    pub white: TexRect,
    pub size: (i32, i32),
}

pub fn blur<'a>(effects: impl Iterator<Item = &'a Effect>) -> f32 {
    let strongest = effects.filter(|e| e.kind == EffectKind::Blur).last();
    strongest.map_or(0.0, |e| (e.intensity() * BLUR_PIXELS) as f32)
}

impl Overlay<'_> {
    fn strip(&mut self, (x, y, w, h): (f32, f32, f32, f32), color: u32, alpha: f64) {
        self.out.push(Quad::sprite(self.white, x, y, false).scaled(w, h).tint(color, 255).opacity(alpha.clamp(0.0, 1.0) as f32));
    }

    fn fill(&mut self, color: u32, alpha: f64) {
        self.strip((0.0, 0.0, self.size.0 as f32, self.size.1 as f32), color, alpha);
    }

    fn vignette(&mut self, color: u32, alpha: f64) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let depth = f64::from(self.size.0.min(self.size.1)) * VIGNETTE_RATIO;
        for row in 0..depth.ceil() as i32 {
            let alpha = alpha.clamp(0.0, 1.0) * (1.0 - (f64::from(row) + 0.5) / depth).max(0.0);
            let at = row as f32;
            self.strip((0.0, at, w, 1.0), color, alpha);
            self.strip((0.0, h - 1.0 - at, w, 1.0), color, alpha);
            self.strip((at, 0.0, 1.0, h), color, alpha);
            self.strip((w - 1.0 - at, 0.0, 1.0, h), color, alpha);
        }
    }

    fn bolts(&mut self, elapsed_ms: f64, alpha: f64) {
        let bend = |y: usize| (y as f64 * 2.13 + elapsed_ms * 0.04).sin() * BOLT_REACH;
        for base in [BOLT_INSET, f64::from(self.size.0) - BOLT_INSET] {
            let mut from = (base as f32, 0.0);
            for y in (BOLT_STEP..self.size.1.max(0) as usize).step_by(BOLT_STEP) {
                let to = ((base + bend(y)) as f32, y as f32);
                let quad = Quad {
                    axis_x: [BOLT_WIDTH, 0.0],
                    axis_y: [to.0 - from.0, to.1 - from.1],
                    ..Quad::sprite(self.white, from.0 - BOLT_WIDTH / 2.0, from.1, false)
                };
                self.out.push(quad.tint(BOLT_COLOR, 255).opacity(alpha.clamp(0.0, 1.0) as f32));
                from = to;
            }
        }
    }

    pub fn effect(&mut self, effect: &Effect) {
        let power = effect.intensity();
        let t = effect.elapsed_ms;
        match effect.kind {
            EffectKind::Damage => self.vignette(13_897_744, power * 0.9),
            EffectKind::Poison => {
                self.fill(6_858_019, power * 0.15);
                self.vignette(3_190_820, power * (0.45 + 0.2 * (t * 0.005).sin()));
            }
            EffectKind::Flash => self.fill(0xFF_FFFF, power * 0.7),
            EffectKind::Heal => {
                self.fill(14_221_278, power * 0.15);
                self.vignette(11_730_899, power * 0.7);
            }
            EffectKind::Shock => {
                let flicker = power * (0.25 + 0.75 * (t * 0.065).sin().abs());
                self.fill(13_236_735, flicker * 0.2);
                self.vignette(8_317_695, flicker);
                self.bolts(t, flicker * 0.8);
            }
            EffectKind::LowHealth => self.vignette(10_158_100, power * (0.18 + heartbeat(t)).min(1.0)),
            EffectKind::Dizzy | EffectKind::Blur => {}
        }
    }

    pub fn bars(&mut self, height: i32) {
        let (w, h, bar) = (self.size.0 as f32, self.size.1 as f32, height as f32);
        shapes::rect(self.out, self.white, (0.0, 0.0, w, bar), 0, 255);
        shapes::rect(self.out, self.white, (0.0, h - bar, w, bar), 0, 255);
    }
}

fn heartbeat(elapsed_ms: f64) -> f64 {
    let phase = elapsed_ms * PI * 2.0 / 1000.0;
    phase.sin().max(0.0).powi(8) + 0.65 * (phase - 1.2).sin().max(0.0).powi(14)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heart_beats_twice_each_second() {
        assert!((heartbeat(250.0) - 1.0).abs() < 1e-2);
        assert!((heartbeat(441.0) - 0.65).abs() < 1e-2);
        assert!(heartbeat(800.0) < 1e-6);
        assert!((heartbeat(1250.0) - heartbeat(250.0)).abs() < 1e-9);
    }

    #[test]
    fn a_vignette_stays_inside_the_screen() {
        let mut out = DrawList::default();
        Overlay { out: &mut out, white: TexRect::default(), size: (200, 100) }.vignette(0, 1.0);
        assert_eq!(out.quads.len(), 4 * 24);
        assert!(out.quads.iter().all(|q| q.origin[0] >= 0.0 && q.origin[0] + q.axis_x[0] <= 200.0 && q.origin[1] + q.axis_y[1] <= 100.0));
    }
}
