use glam::DVec3;

pub const RESTING: DVec3 = DVec3::new(-135.0, 30.0, 0.0);
pub const RESTING_DEPTH: DVec3 = DVec3::new(-135.0, 0.5, 0.0);
const DEPTH_ROLL: f64 = 5.0;
const DURATION_MS: f64 = 5000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timed {
    until_ms: Option<f64>,
}

impl Timed {
    pub fn start(&mut self, now_ms: f64) {
        if !self.is_on(now_ms) {
            self.until_ms = Some(now_ms + DURATION_MS);
        }
    }

    pub fn is_on(&self, now_ms: f64) -> bool {
        self.until_ms.is_some_and(|until| now_ms < until)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angles {
    pub direction: DVec3,
    pub depth: DVec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turning {
    shaking: bool,
    counter: u32,
    turned: bool,
    original: DVec3,
    depth: DVec3,
}

impl Default for Turning {
    fn default() -> Self {
        Self { shaking: false, counter: 0, turned: false, original: RESTING, depth: RESTING_DEPTH }
    }
}

fn wave(degrees: u32) -> f64 {
    f64::from(degrees).to_radians().sin()
}

impl Turning {
    pub fn is_idle(&self) -> bool {
        !self.shaking && !self.turned
    }

    pub fn step(&mut self, shake: bool, rotate: bool) -> Angles {
        if self.turned {
            self.original.x += 1.0;
            self.depth = DVec3::new(self.original.x, self.original.y, DEPTH_ROLL);
        }
        self.shaking = shake;
        if rotate && !self.shaking {
            self.turned = !self.turned;
        }
        if !self.shaking {
            self.counter = 0;
            return Angles { direction: self.original, depth: self.depth };
        }
        self.counter += 1;
        let sway = DVec3::new(wave(self.counter * 5) * 2.0, wave(self.counter) * 5.0, wave(self.counter * 10) * 2.0);
        Angles { direction: self.original + sway, depth: self.depth }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shaken_room_sways_and_comes_back_to_rest() {
        let mut turning = Turning::default();
        let shaken = turning.step(true, false).direction;
        assert!((shaken.x - (RESTING.x + 5f64.to_radians().sin() * 2.0)).abs() < 1e-9);
        assert!(!turning.is_idle());
        assert_eq!(turning.step(false, false).direction, RESTING);
        assert!(turning.is_idle());
    }

    #[test]
    fn a_rotated_room_turns_a_degree_every_two_steps() {
        let mut turning = Turning::default();
        for _ in 0..10 {
            turning.step(false, true);
        }
        assert_eq!(turning.step(false, false).direction.x, RESTING.x + 5.0);
        assert!(turning.is_idle());
    }

    #[test]
    fn an_effect_lasts_five_seconds_and_does_not_restart_while_running() {
        let mut timed = Timed::default();
        assert!(!timed.is_on(0.0));
        timed.start(100.0);
        timed.start(3000.0);
        assert!(timed.is_on(5099.0) && !timed.is_on(5100.0));
    }
}
