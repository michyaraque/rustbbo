use ui::animation::easing::ease_out_cubic;

const EASE_RATE: f32 = 7.0;
const SETTLED: f32 = 0.995;
const FADE_IN: f32 = 0.35;
const FADE_OUT: f32 = 0.45;
const RISE: f32 = 12.0;
const CONTENT_LEAD: f32 = 0.6;
const SHINE_PERIOD: f32 = 1.6;

#[derive(Debug, Default, Clone, Copy)]
pub struct Motion {
    active: bool,
    shown: f32,
    appear: f32,
    leaving: Option<f32>,
    shine: f32,
}

fn ease_out(t: f32) -> f32 {
    ease_out_cubic(f64::from(t)) as f32
}

impl Motion {
    pub fn advance(&mut self, visible: bool, progress: f32, dt: f32) {
        if visible && (!self.active || self.leaving.is_some()) {
            *self = Self { active: true, ..Self::default() };
        }
        if !self.active {
            return;
        }
        self.appear += dt;
        self.shine = (self.shine + dt / SHINE_PERIOD).fract();
        let target = if visible { progress } else { 1.0 };
        self.shown = (self.shown + (target - self.shown) * (1.0 - (-dt * EASE_RATE).exp())).max(self.shown);
        if visible {
            return;
        }
        if self.shown >= SETTLED {
            self.shown = 1.0;
            let leaving = self.leaving.get_or_insert(0.0);
            *leaving += dt;
            if *leaving >= FADE_OUT {
                self.active = false;
            }
        }
    }

    pub fn alpha(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let out = self.leaving.map_or(0.0, |t| ease_out(t / FADE_OUT));
        ease_out(self.appear / FADE_IN) * (1.0 - out)
    }

    pub fn content_alpha(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let out = self.leaving.map_or(0.0, |t| ease_out(t / (FADE_OUT * CONTENT_LEAD)));
        ease_out(self.appear / FADE_IN) * (1.0 - out)
    }

    pub fn rise(&self) -> f32 {
        ((1.0 - ease_out(self.appear / FADE_IN)) * RISE).round()
    }

    pub fn shown(&self) -> f32 {
        self.shown
    }

    pub fn shine(&self) -> f32 {
        self.shine
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn run(motion: &mut Motion, visible: bool, progress: f32, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as usize {
            motion.advance(visible, progress, STEP);
        }
    }

    #[test]
    fn the_bar_glides_towards_the_progress_without_going_back() {
        let mut m = Motion::default();
        run(&mut m, true, 0.5, 0.1);
        let early = m.shown();
        assert!(early > 0.0 && early < 0.5);
        run(&mut m, true, 0.5, 2.0);
        assert!((m.shown() - 0.5).abs() < 0.01);
        run(&mut m, true, 0.3, 0.5);
        assert!(m.shown() >= 0.49);
    }

    #[test]
    fn it_fades_in_then_finishes_the_bar_before_fading_out() {
        let mut m = Motion::default();
        assert_eq!(m.alpha(), 0.0);
        run(&mut m, true, 0.8, 0.1);
        assert!(m.alpha() > 0.0 && m.alpha() < 1.0);
        run(&mut m, true, 0.8, 1.0);
        assert_eq!(m.alpha(), 1.0);
        run(&mut m, false, 0.8, 0.1);
        assert!(m.alpha() == 1.0 && m.shown() < 1.0);
        while m.shown() < 1.0 {
            m.advance(false, 0.8, STEP);
        }
        run(&mut m, false, 0.8, 0.1);
        assert!(m.content_alpha() < m.alpha() && m.alpha() > 0.0);
        run(&mut m, false, 0.8, 1.0);
        assert_eq!((m.alpha(), m.content_alpha()), (0.0, 0.0));
    }

    #[test]
    fn showing_again_starts_over() {
        let mut m = Motion::default();
        run(&mut m, true, 1.0, 2.0);
        run(&mut m, false, 1.0, 2.0);
        run(&mut m, true, 0.1, STEP);
        assert!(m.alpha() < 1.0 && m.shown() < 0.1);
    }
}
