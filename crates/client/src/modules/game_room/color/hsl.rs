use room::color::{hsl_to_rgb, rgb_to_hsl};

pub const WHITE: u32 = 0xFFFFFF;
const TRANSITION_MS: f64 = 1500.0;

fn round(v: f64) -> u32 {
    (v + 0.5).floor() as u32
}

pub fn multiply_rounded(a: u32, b: u32) -> u32 {
    let ch = |s: u32| round((((a >> s) & 255) * ((b >> s) & 255)) as f64 / 255.0) << s;
    ch(16) | ch(8) | ch(0)
}

#[derive(Debug, Clone, Copy)]
pub struct Transitioner {
    color: u32,
    light: f64,
    original: u32,
    start_light: f64,
    target: u32,
    target_light: f64,
    changed_at: Option<f64>,
}

impl Transitioner {
    pub fn new(color: u32, light: u8) -> Self {
        let light = light as f64;
        Self { color, light, original: color, start_light: light, target: color, target_light: light, changed_at: None }
    }

    pub fn start(&mut self, color: u32, light: u8, now: f64) {
        self.original = self.color;
        self.start_light = self.light;
        self.target = color;
        self.target_light = light as f64;
        self.changed_at = Some(now);
    }

    pub fn update(&mut self, now: f64) -> bool {
        let Some(at) = self.changed_at.filter(|&t| t != 0.0) else { return false };
        if now - at >= TRANSITION_MS {
            self.color = self.target;
            self.light = self.target_light;
            self.changed_at = None;
            return true;
        }
        let k = (now - at) / TRANSITION_MS;
        let mix = |s: u32| {
            let (from, to) = (((self.original >> s) & 255) as f64, ((self.target >> s) & 255) as f64);
            ((from + (to - from) * k) as i64 as u32 & 255) << s
        };
        self.color = mix(16) | mix(8) | mix(0);
        self.light = self.start_light + (self.target_light - self.start_light) * k;
        true
    }

    pub fn color(&self) -> u32 {
        let hsl = (rgb_to_hsl(self.color) & 0xFFFF00) + (self.light as u32 & 255);
        hsl_to_rgb(hsl)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips_primary_colours() {
        assert_eq!(hsl_to_rgb(rgb_to_hsl(0xFF0000)), 0xFF0101, "the lightness rounds up to 128");
        assert_eq!(rgb_to_hsl(0xFFFFFF), 0x0000FF);
        assert_eq!(hsl_to_rgb(0x000080), 0x808080);
        assert_eq!(rgb_to_hsl(0x00FF00), (85 << 16) | (255 << 8) | 128);
    }

    #[test]
    fn transitions_blend_over_one_and_a_half_seconds() {
        let mut t = Transitioner::new(WHITE, 255);
        t.start(0x000000, 0, 1000.0);
        assert!(t.update(1750.0));
        assert_eq!(t.color, 0x7F7F7F);
        assert!(t.update(2500.0));
        assert_eq!(t.color(), 0);
        assert!(!t.update(2600.0));
    }

    #[test]
    fn brightness_replaces_the_lightness() {
        let mut t = Transitioner::new(WHITE, 255);
        t.start(0xFF0000, 128, 1.0);
        t.update(2000.0);
        assert_eq!(t.color(), hsl_to_rgb(0x00FF80));
    }
}
