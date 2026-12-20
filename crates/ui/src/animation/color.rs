use super::easing::lerp;

const RGB: u32 = 0xFF_FFFF;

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

    pub fn target(&self) -> u32 {
        self.target
    }

    pub fn snap_to(&mut self, rgb: u32, now: f64) {
        let rgb = rgb & RGB;
        *self = Self { source: rgb, start_ms: now, target: rgb, value: rgb, ..*self };
    }

    pub fn set_target(&mut self, rgb: u32, now: f64) {
        self.update(now);
        self.source = self.value;
        self.start_ms = now;
        self.target = rgb & RGB;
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
        let mix = |shift: u32| (lerp(((self.source >> shift) & 255) as f64, ((self.target >> shift) & 255) as f64, t).round() as u32) << shift;
        self.value = mix(16) | mix(8) | mix(0);
        before != self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_blend_per_channel_until_the_duration_ends() {
        let mut color = AnimatedColor::new(100.0);
        color.snap_to(0x000000, 0.0);
        color.set_target(0xFF0080, 0.0);
        color.update(50.0);
        assert_eq!(color.value(), 0x800040);
        color.update(100.0);
        assert_eq!(color.value(), 0xFF0080);
    }
}
