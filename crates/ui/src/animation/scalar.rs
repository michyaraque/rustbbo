const MAX_INTEGRATION_STEP_MS: f64 = 8.0;

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dynamics {
    pub acceleration: f64,
    pub max_speed: f64,
    pub settle_epsilon: f64,
    pub deceleration: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimatedScalar {
    acceleration: f64,
    deceleration: f64,
    max_speed: f64,
    settle_epsilon: f64,
    last_update_ms: f64,
    speed: f64,
    target: f64,
    value: f64,
}

impl AnimatedScalar {
    pub fn new(dynamics: Dynamics) -> Self {
        let Dynamics { acceleration, max_speed, settle_epsilon, deceleration } = dynamics;
        Self {
            acceleration: acceleration.max(0.0),
            deceleration: deceleration.max(0.0),
            max_speed: max_speed.max(0.0),
            settle_epsilon: settle_epsilon.max(0.0),
            last_update_ms: 0.0,
            speed: 0.0,
            target: 0.0,
            value: 0.0,
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn snap_to(&mut self, value: f64, now: f64) {
        self.last_update_ms = now;
        self.speed = 0.0;
        self.target = value;
        self.value = value;
    }

    pub fn set_target(&mut self, target: f64, now: f64) {
        self.update(now);
        self.target = target;
        self.last_update_ms = now;
        let direction = self.direction_to_target();
        if direction == 0.0 {
            self.settle();
            return;
        }
        self.speed = direction * self.speed.abs().min(self.max_speed);
    }

    pub fn needs_update(&self, pixel_scale: f64) -> bool {
        if pixel_scale > 0.0 && (self.target * pixel_scale).trunc() != (self.value * pixel_scale).trunc() {
            return true;
        }
        (self.target - self.value).abs() > self.settle_epsilon || self.speed.abs() > self.settle_epsilon
    }

    pub fn update(&mut self, now: f64) -> bool {
        let mut elapsed = (now - self.last_update_ms).max(0.0);
        if elapsed <= 0.0 || self.is_settled() {
            self.last_update_ms = now;
            return false;
        }
        let before = self.value;
        while elapsed > 0.0 && !self.is_settled() {
            let step = elapsed.min(MAX_INTEGRATION_STEP_MS);
            self.integrate(step);
            elapsed -= step;
        }
        self.last_update_ms = now;
        self.value != before
    }

    fn settle(&mut self) -> bool {
        let changed = self.value != self.target || self.speed != 0.0;
        self.value = self.target;
        self.speed = 0.0;
        changed
    }

    fn integrate(&mut self, dt: f64) {
        let delta = self.target - self.value;
        let direction = sign(delta);
        if direction == 0.0 || delta.abs() <= self.settle_epsilon {
            self.settle();
            return;
        }
        let a = self.acceleration_for(direction);
        let next = self.value + self.speed * dt + 0.5 * a * dt * dt;
        let mut speed = self.speed + a * dt;
        if sign(self.target - next) != direction || (self.target - next).abs() <= self.settle_epsilon {
            self.settle();
            return;
        }
        if self.max_speed > 0.0 && speed.abs() > self.max_speed {
            speed = sign(speed) * self.max_speed;
        }
        if self.speed != 0.0 && sign(speed) != sign(self.speed) && sign(a) != direction {
            speed = 0.0;
        }
        self.value = next;
        self.speed = speed;
    }

    fn acceleration_for(&self, direction: f64) -> f64 {
        let toward = self.speed * direction;
        if toward < 0.0 {
            return direction * self.acceleration;
        }
        let braking = if self.deceleration > 0.0 { toward * toward / (2.0 * self.deceleration) } else { 0.0 };
        if braking >= (self.target - self.value).abs() {
            -direction * self.deceleration
        } else if (self.max_speed > 0.0 && toward >= self.max_speed) || self.acceleration <= 0.0 {
            0.0
        } else {
            direction * self.acceleration
        }
    }

    fn direction_to_target(&self) -> f64 {
        let delta = self.target - self.value;
        if delta.abs() <= self.settle_epsilon { 0.0 } else { sign(delta) }
    }

    fn is_settled(&self) -> bool {
        (self.target - self.value).abs() <= self.settle_epsilon && self.speed.abs() <= self.settle_epsilon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scalar_eases_towards_its_target_and_settles() {
        let mut s = AnimatedScalar::new(Dynamics { acceleration: 1e-5, max_speed: 0.003, settle_epsilon: 1e-4, deceleration: 1e-5 });
        s.snap_to(0.0, 0.0);
        s.set_target(1.0, 0.0);
        assert!(s.update(100.0));
        let mid = s.value();
        assert!(mid > 0.0 && mid < 1.0);
        s.update(5000.0);
        assert_eq!(s.value(), 1.0);
    }
}
