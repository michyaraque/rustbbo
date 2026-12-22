use std::f64::consts::PI;

const FRAME_MS: f64 = 1000.0 / 60.0;
const MAX_ELAPSED_MS: f64 = 250.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    pub slowest: f64,
    pub frames: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glide {
    pace: Pace,
    value: f64,
    target: f64,
    distance: f64,
    speed: f64,
    is_starting: bool,
    pending_ms: f64,
}

impl Glide {
    pub fn resting_at(value: f64, pace: Pace) -> Self {
        Self { pace, value, target: value, distance: 0.0, speed: 0.0, is_starting: false, pending_ms: 0.0 }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn is_resting(&self) -> bool {
        self.value == self.target
    }

    pub fn aim(&mut self, target: f64) {
        if self.is_resting() {
            self.pending_ms = 0.0;
        }
        self.target = target;
        self.distance = (target - self.value).abs();
        self.is_starting = self.distance > 0.0;
        if !self.is_starting {
            self.speed = 0.0;
        }
    }

    pub fn advance(&mut self, elapsed_ms: f64) {
        if self.is_resting() {
            return;
        }
        self.pending_ms += elapsed_ms.clamp(0.0, MAX_ELAPSED_MS);
        while self.pending_ms >= FRAME_MS && !self.is_resting() {
            self.pending_ms -= FRAME_MS;
            self.step();
        }
    }

    fn step(&mut self) {
        let remaining = self.target - self.value;
        let left = remaining.abs();
        if left <= self.pace.slowest {
            *self = Self::resting_at(self.target, self.pace);
            return;
        }
        self.distance = self.distance.max(left);
        let slow = self.pace.slowest * 0.5;
        let fast = self.distance / self.pace.frames;
        let mut speed = slow + (fast - slow) * (PI * left / self.distance).sin();
        if self.is_starting {
            if speed < self.speed {
                speed = self.speed.min(left);
            } else {
                self.is_starting = false;
            }
        }
        self.speed = speed;
        self.value += remaining.signum() * speed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace { slowest: 0.12, frames: 9.0 };

    fn frames_to_rest(glide: &mut Glide) -> usize {
        (1..100)
            .find(|_| {
                glide.advance(FRAME_MS);
                glide.is_resting()
            })
            .unwrap()
    }

    #[test]
    fn a_glide_starts_slowly_and_lands_on_its_target() {
        let mut glide = Glide::resting_at(0.0, PACE);
        glide.aim(1.0);
        glide.advance(FRAME_MS);
        assert!((glide.value() - 0.06).abs() < 1e-9);
        assert_eq!((frames_to_rest(&mut glide), glide.value()), (10, 1.0));
    }

    #[test]
    fn turning_back_keeps_the_speed_it_had() {
        let mut glide = Glide::resting_at(1.0, PACE);
        glide.aim(0.0);
        glide.advance(FRAME_MS * 5.5);
        let (before, speed) = (glide.value(), glide.speed);
        assert!(before > 0.0 && before < 1.0);
        glide.aim(1.0);
        glide.advance(FRAME_MS);
        assert!(glide.value() - before >= speed - 1e-9);
        frames_to_rest(&mut glide);
        assert_eq!(glide.value(), 1.0);
    }
}
