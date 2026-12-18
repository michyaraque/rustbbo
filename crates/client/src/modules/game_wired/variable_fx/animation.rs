use super::color::{Extra, band_rgb, target_paint_color};
use super::ids::ColorType;

pub use crate::animated_scalar::AnimatedScalar;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimatedColor {
    duration_ms: f64,
    source: u32,
    start_ms: f64,
    target: u32,
    value: u32,
}

impl AnimatedColor {
    pub fn new(duration_ms: f64) -> Self {
        Self { duration_ms: duration_ms.trunc().max(0.0), source: 0, start_ms: 0.0, target: 0, value: 0 }
    }

    pub fn value(&self) -> u32 {
        self.value
    }

    pub fn snap_to(&mut self, rgb: u32, now: f64) {
        let rgb = rgb & 0xFF_FFFF;
        self.source = rgb;
        self.start_ms = now;
        self.target = rgb;
        self.value = rgb;
    }

    pub fn set_target(&mut self, rgb: u32, now: f64) {
        self.update(now);
        self.source = self.value;
        self.start_ms = now;
        self.target = rgb & 0xFF_FFFF;
    }

    pub fn needs_update(&self) -> bool {
        self.value != self.target
    }

    pub fn update(&mut self, now: f64) -> bool {
        let before = self.value;
        if self.duration_ms == 0.0 || now >= self.start_ms + self.duration_ms {
            self.value = self.target;
            return before != self.value;
        }
        let t = ((now - self.start_ms) / self.duration_ms).max(0.0);
        let mix = |shift: u32| {
            let (a, b) = (((self.source >> shift) & 255) as f64, ((self.target >> shift) & 255) as f64);
            ((a + (b - a) * t).round() as u32) << shift
        };
        self.value = mix(16) | mix(8) | mix(0);
        before != self.value
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ColorSource<'a> {
    pub color: ColorType,
    pub extra: &'a Extra,
    pub progress: f64,
    pub status_extra: &'a Extra,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimatedPaintColor {
    color: AnimatedColor,
    band: Option<i32>,
    target_rgb: Option<u32>,
    band_direction: i32,
}

fn int_sign(v: i32) -> i32 {
    v.signum()
}

impl AnimatedPaintColor {
    pub fn new(duration_ms: f64) -> Self {
        Self { color: AnimatedColor::new(duration_ms), band: None, target_rgb: None, band_direction: 0 }
    }

    pub fn value(&self) -> u32 {
        self.color.value()
    }

    pub fn argb(&self) -> u32 {
        0xFF00_0000 | self.color.value()
    }

    pub fn snap_to(&mut self, source: ColorSource, now: f64) {
        let paint = target_paint_color(source.color, source.extra, source.progress, source.status_extra);
        let rgb = paint.rgb & 0xFF_FFFF;
        self.color.snap_to(rgb, now);
        self.band = paint.band;
        self.target_rgb = Some(rgb);
        self.band_direction = 0;
    }

    pub fn set_target(&mut self, source: ColorSource, now: f64) {
        self.sync_target(source, now);
    }

    pub fn needs_update(&self) -> bool {
        self.color.needs_update()
    }

    pub fn update(&mut self, source: ColorSource, now: f64) -> bool {
        let a = self.sync_target(source, now);
        let b = self.color.update(now);
        let c = self.sync_target(source, now);
        a || b || c
    }

    fn sync_target(&mut self, source: ColorSource, now: f64) -> bool {
        let paint = target_paint_color(source.color, source.extra, source.progress, source.status_extra);
        if paint.snap {
            return self.snap_color_target(paint.rgb, now);
        }
        let Some(band) = paint.band else {
            return self.set_color_target(paint.rgb, None, now);
        };
        let next = self.next_band(band);
        let rgb = band_rgb(source.color, next).unwrap_or(paint.rgb);
        self.set_color_target(rgb, Some(next), now)
    }

    fn set_color_target(&mut self, rgb: u32, band: Option<i32>, now: f64) -> bool {
        let rgb = rgb & 0xFF_FFFF;
        if self.target_rgb == Some(rgb) && self.band == band {
            return false;
        }
        let previous = self.band;
        self.color.set_target(rgb, now);
        self.band = band;
        self.target_rgb = Some(rgb);
        self.band_direction = match (previous, band) {
            (Some(p), Some(b)) => int_sign(b - p),
            _ => 0,
        };
        true
    }

    fn snap_color_target(&mut self, rgb: u32, now: f64) -> bool {
        let rgb = rgb & 0xFF_FFFF;
        if self.target_rgb == Some(rgb) && self.band.is_none() && self.color.value() == rgb {
            return false;
        }
        self.color.snap_to(rgb, now);
        self.band = None;
        self.target_rgb = Some(rgb);
        self.band_direction = 0;
        true
    }

    fn next_band(&self, band: i32) -> i32 {
        let Some(current) = self.band else { return band };
        if band == current {
            return current;
        }
        let direction = int_sign(band - current);
        let at_target = Some(self.color.value()) == self.target_rgb;
        if !at_target && direction == self.band_direction {
            current
        } else if at_target {
            current + direction
        } else {
            band
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_accelerates_then_settles_on_the_target() {
        let mut s = AnimatedScalar::new(1e-5, 0.003, 1e-4, 8e-6);
        s.snap_to(0.0, 0.0);
        s.set_target(1.0, 0.0);
        assert!(s.needs_update(61.0));
        s.update(100.0);
        assert!(s.value() > 0.0 && s.value() < 0.1);
        s.update(5000.0);
        assert_eq!(s.value(), 1.0);
        assert!(!s.needs_update(61.0));
    }

    #[test]
    fn color_interpolates_channels_over_its_duration() {
        let mut c = AnimatedColor::new(300.0);
        c.snap_to(0x000000, 0.0);
        c.set_target(0xFF0080, 0.0);
        c.update(150.0);
        assert_eq!(c.value(), 0x800040);
        c.update(300.0);
        assert_eq!(c.value(), 0xFF0080);
    }

    #[test]
    fn red_to_green_steps_through_each_band() {
        let mut p = AnimatedPaintColor::new(300.0);
        let src = |progress| ColorSource { color: ColorType::DynamicRedToGreen, extra: &[], progress, status_extra: &[] };
        p.snap_to(src(0.0), 0.0);
        p.update(src(1.0), 0.0);
        assert_eq!(p.target_rgb, Some(super::super::color::RED_TO_GREEN_BANDS[1]));
        p.update(src(1.0), 400.0);
        assert_eq!(p.target_rgb, Some(super::super::color::RED_TO_GREEN_BANDS[2]));
    }
}
