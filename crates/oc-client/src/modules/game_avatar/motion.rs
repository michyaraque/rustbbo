use glam::DVec3;

const STEP_MS: f64 = 500.0;

#[derive(Debug, Clone, Copy)]
pub struct Motion {
    from: DVec3,
    delta: DVec3,
    elapsed: f64,
}

impl Motion {
    pub fn at(position: DVec3) -> Self {
        Self { from: position, delta: DVec3::ZERO, elapsed: STEP_MS }
    }

    pub fn place(&mut self, position: DVec3) {
        if self.is_moving() && (self.from + self.delta - position).length() < 1e-6 {
            return;
        }
        *self = Self::at(position);
    }

    pub fn walk(&mut self, from: DVec3, to: DVec3) {
        *self = Self { from, delta: to - from, elapsed: 0.0 };
    }

    pub fn advance(&mut self, dt_ms: f64) {
        self.elapsed = (self.elapsed + dt_ms).min(STEP_MS);
    }

    pub fn is_moving(&self) -> bool {
        self.elapsed < STEP_MS
    }

    pub fn position(&self) -> DVec3 {
        self.from + self.delta * (self.elapsed / STEP_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_one_step() {
        let mut m = Motion::at(DVec3::new(1.0, 1.0, 0.0));
        m.walk(DVec3::new(1.0, 1.0, 0.0), DVec3::new(2.0, 1.0, 0.0));
        m.advance(250.0);
        assert_eq!(m.position(), DVec3::new(1.5, 1.0, 0.0));
        m.advance(1000.0);
        assert_eq!(m.position(), DVec3::new(2.0, 1.0, 0.0));
        assert!(!m.is_moving());
    }
}
