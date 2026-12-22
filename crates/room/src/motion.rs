use glam::DVec3;

pub const DEFAULT_UPDATE_INTERVAL: i64 = 500;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub target: Option<DVec3>,
    pub animation_time: Option<i64>,
    pub overshoot: Option<i64>,
    pub curve: Option<f64>,
}

impl Move {
    pub fn to(target: Option<DVec3>) -> Self {
        Self { target, animation_time: None, overshoot: None, curve: None }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MovingObject {
    location: DVec3,
    loc: DVec3,
    delta: DVec3,
    last_update: i64,
    change_time: i64,
    interval: f64,
    overshoot: Option<i64>,
    curve: Option<f64>,
}

impl MovingObject {
    pub fn at(location: DVec3) -> Self {
        Self {
            location,
            loc: location,
            delta: DVec3::ZERO,
            last_update: 0,
            change_time: 0,
            interval: DEFAULT_UPDATE_INTERVAL as f64,
            overshoot: None,
            curve: None,
        }
    }

    pub fn updated_at(mut self, time: i64) -> Self {
        self.last_update = time;
        self
    }

    pub fn position(&self) -> DVec3 {
        self.location
    }

    pub fn destination(&self) -> Option<DVec3> {
        self.is_moving().then(|| self.loc + self.delta)
    }

    pub fn is_moving(&self) -> bool {
        self.delta.length() > 0.0
    }

    pub fn set_location(&mut self, location: DVec3) {
        self.location = location;
        self.loc = location;
        self.delta = DVec3::ZERO;
    }

    pub fn move_to(&mut self, location: DVec3, m: Move, now: i64) {
        self.set_location(location);
        self.interval = m.animation_time.unwrap_or(DEFAULT_UPDATE_INTERVAL).max(1) as f64;
        self.overshoot = m.overshoot.filter(|&o| o != 0);
        self.curve = m.curve.filter(|c| !c.is_nan() && *c != 0.0);
        self.change_time = if self.last_update > 0 { self.last_update } else { now };
        self.delta = m.target.unwrap_or(location) - self.loc;
        if let Some(overshoot) = self.overshoot
            && self.interval != 0.0
        {
            let overshoot = overshoot as f64;
            let z = self.delta.z;
            self.delta *= (self.interval + overshoot) / self.interval;
            self.delta.z = z;
            self.interval += overshoot;
        }
    }

    pub fn set_interval(&mut self, interval: f64) {
        self.interval = if interval <= 0.0 { 1.0 } else { interval };
        self.overshoot = None;
        self.curve = None;
    }

    fn half_interval(&self) -> f64 {
        if self.interval.is_finite() { ((self.interval as i64 as i32) >> 1) as f64 } else { 0.0 }
    }

    pub fn update(&mut self, now: i64) {
        if self.is_moving() {
            let mut elapsed = (now - self.change_time) as f64;
            if elapsed == self.half_interval() {
                elapsed += 1.0;
            }
            elapsed = elapsed.min(self.interval);
            let mut at = self.loc + self.delta * (elapsed / self.interval);
            at.z += self.curve_offset(elapsed);
            self.location = at;
            if elapsed == self.interval {
                self.delta = DVec3::ZERO;
            }
        }
        self.last_update = now;
    }

    fn curve_offset(&self, elapsed: f64) -> f64 {
        let Some(curve) = self.curve else { return 0.0 };
        let (e, t) = (elapsed, self.interval);
        4.0 * ((curve / 100.0) * (self.delta.length() / 4.0) / (t * t)) * e * (t - e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(x: f64, y: f64, z: f64) -> DVec3 {
        DVec3::new(x, y, z)
    }

    #[test]
    fn moves_linearly_over_the_default_interval_from_the_last_update() {
        let mut m = MovingObject::at(tile(1.0, 1.0, 0.0));
        m.update(1000);
        m.move_to(tile(1.0, 1.0, 0.0), Move::to(Some(tile(2.0, 1.0, 0.0))), 1010);
        m.update(1100);
        assert!((m.position().x - 1.2).abs() < 1e-9);
        m.update(1500);
        assert_eq!(m.position(), tile(2.0, 1.0, 0.0));
        assert!(!m.is_moving());
    }

    #[test]
    fn the_midpoint_frame_is_skipped_by_one_millisecond() {
        let mut m = MovingObject::at(tile(0.0, 0.0, 0.0));
        m.move_to(tile(0.0, 0.0, 0.0), Move::to(Some(tile(1.0, 0.0, 0.0))), 100);
        m.update(350);
        assert!((m.position().x - 251.0 / 500.0).abs() < 1e-9);
    }

    #[test]
    fn overshoot_stretches_the_path_but_not_the_height() {
        let mut m = MovingObject::at(tile(0.0, 0.0, 0.0));
        let step = Move { target: Some(tile(2.0, 0.0, 1.0)), animation_time: Some(400), overshoot: Some(100), curve: None };
        m.move_to(tile(0.0, 0.0, 0.0), step, 1);
        m.update(501);
        assert_eq!(m.position(), tile(2.5, 0.0, 1.0));
    }

    #[test]
    fn a_fractional_interval_still_completes() {
        let mut m = MovingObject::at(tile(0.0, 0.0, 0.0));
        m.move_to(tile(0.0, 0.0, 0.0), Move::to(Some(tile(1.0, 0.0, 0.0))), 100);
        m.set_interval(500.0 / 3.0);
        m.update(183);
        assert!((m.position().x - 84.0 / (500.0 / 3.0)).abs() < 1e-9);
        m.update(300);
        assert_eq!(m.position(), tile(1.0, 0.0, 0.0));
        assert!(!m.is_moving());
    }

    #[test]
    fn an_infinite_interval_never_leaves_the_start() {
        let mut m = MovingObject::at(tile(0.0, 0.0, 0.0));
        m.move_to(tile(0.0, 0.0, 0.0), Move::to(Some(tile(1.0, 0.0, 0.0))), 100);
        m.set_interval(f64::INFINITY);
        m.update(10_000);
        assert_eq!(m.position(), tile(0.0, 0.0, 0.0));
        assert!(m.is_moving());
    }

    #[test]
    fn curve_lifts_the_middle_of_the_path() {
        let mut m = MovingObject::at(tile(0.0, 0.0, 0.0));
        let jump = Move { target: Some(tile(4.0, 0.0, 0.0)), animation_time: Some(400), overshoot: None, curve: Some(100.0) };
        m.move_to(tile(0.0, 0.0, 0.0), jump, 1);
        m.update(101);
        assert!((m.position().z - 4.0 * (1.0 / 160000.0) * 100.0 * 300.0).abs() < 1e-9);
        m.update(401);
        assert_eq!(m.position(), tile(4.0, 0.0, 0.0));
    }
}
