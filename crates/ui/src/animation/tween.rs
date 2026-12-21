use super::easing::{Easing, lerp};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween {
    from: f64,
    to: f64,
    elapsed: f64,
    duration: f64,
    easing: Easing,
}

impl Tween {
    pub fn new(from: f64, to: f64, duration: f64) -> Self {
        Self { from, to, elapsed: 0.0, duration, easing: Easing::default() }
    }

    pub fn with_easing(self, easing: Easing) -> Self {
        Self { easing, ..self }
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    pub fn advance(&mut self, dt: f64) -> (f64, bool) {
        self.elapsed += dt;
        let t = if self.duration > 0.0 { (self.elapsed / self.duration).min(1.0) } else { 1.0 };
        if t >= 1.0 { (self.to, true) } else { (lerp(self.from, self.to, self.easing.apply(t)), false) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tween_eases_out_and_lands_on_its_target() {
        let mut tween = Tween::new(0.0, 100.0, 100.0);
        assert_eq!(tween.advance(50.0), (87.5, false));
        assert_eq!(tween.advance(60.0), (100.0, true));
        let mut linear = Tween::new(10.0, 20.0, 4.0).with_easing(Easing::Linear);
        assert_eq!(linear.advance(1.0), (12.5, false));
    }
}
