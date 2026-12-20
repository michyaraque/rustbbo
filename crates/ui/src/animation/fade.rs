#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayedFade {
    shown_ms: f64,
    delay_ms: f64,
    fade_ms: f64,
    fades: bool,
}

impl DelayedFade {
    pub fn new(now_ms: f64, delay_ms: f64, fade_ms: f64, fades: bool) -> Self {
        Self { shown_ms: now_ms, delay_ms, fade_ms, fades }
    }

    pub fn with_delay(self, delay_ms: f64) -> Self {
        Self { delay_ms, ..self }
    }

    pub fn blend(self, now_ms: f64) -> f64 {
        let fading = now_ms - self.shown_ms - self.delay_ms;
        if !self.fades || fading <= 0.0 { 1.0 } else { 1.0 - fading / self.fade_ms }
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
        let fade = DelayedFade::new(1000.0, 3000.0, 500.0, true);
        assert_eq!(fade.blend(3000.0), 1.0);
        assert_eq!(fade.blend(4250.0), 0.5);
        assert!(fade.gone(4500.0));
        assert_eq!(DelayedFade::new(1000.0, 3000.0, 500.0, false).blend(9000.0), 1.0);
    }

    #[test]
    fn a_longer_delay_holds_the_view_longer() {
        let fade = DelayedFade::new(0.0, 3000.0, 500.0, true).with_delay(8000.0);
        assert_eq!(fade.blend(7999.0), 1.0);
        assert_eq!(fade.blend(8250.0), 0.5);
        assert!(fade.gone(8500.0));
    }
}
