const FADE_DELAY_MS: f64 = 3000.0;
const FADE_MS: f64 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContextFade {
    shown_ms: f64,
    fades: bool,
}

impl ContextFade {
    pub fn new(now_ms: f64, fades: bool) -> Self {
        Self { shown_ms: now_ms, fades }
    }

    pub fn blend(self, now_ms: f64) -> f64 {
        let fading = now_ms - self.shown_ms - FADE_DELAY_MS;
        if !self.fades || fading <= 0.0 { 1.0 } else { 1.0 - fading / FADE_MS }
    }

    pub fn gone(self, now_ms: f64) -> bool {
        self.blend(now_ms) <= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_out_after_the_delay_only_when_asked() {
        let fade = ContextFade::new(1000.0, true);
        assert_eq!(fade.blend(3000.0), 1.0);
        assert_eq!(fade.blend(4250.0), 0.5);
        assert!(fade.gone(4500.0));
        assert_eq!(ContextFade::new(1000.0, false).blend(9000.0), 1.0);
    }
}
