pub const LINEAR_INTERPOLATION_MS: f64 = 150.0;
const DESKTOP_MARGIN_LEFT: f64 = 85.0;
const DESKTOP_MARGIN_RIGHT: f64 = 190.0;

#[derive(Debug, Clone, Default)]
pub struct Motion {
    time_ms: f64,
    move_start: f64,
    start: (f64, f64),
    target: (f64, f64),
    speed: (f64, f64),
    proxy_x: f64,
    pub x: f64,
    pub y: f64,
    pan_x: f64,
    pub width: f64,
    pub stage_width: f64,
    pub border_limited: bool,
    pub hit_margin: bool,
    pub visible: bool,
}

impl Motion {
    pub fn new(width: f64, border_limited: bool) -> Self {
        Self { width, border_limited, ..Self::default() }
    }

    fn set_proxy_x(&mut self, value: f64) {
        self.proxy_x = value;
        if self.border_limited {
            let mut x = self.proxy_x + self.pan_x;
            self.hit_margin = false;
            let right = self.stage_width - DESKTOP_MARGIN_RIGHT - self.width;
            if x > right {
                x = right;
                self.hit_margin = true;
            }
            if x < DESKTOP_MARGIN_LEFT {
                x = DESKTOP_MARGIN_LEFT;
                self.hit_margin = true;
            }
            self.x = x;
            return;
        }
        self.x = self.proxy_x + self.pan_x;
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        if self.target != (x, y) {
            self.move_start = self.time_ms;
            self.start = (self.proxy_x, self.y);
            self.target = (x, y);
            self.speed = ((x - self.proxy_x) / LINEAR_INTERPOLATION_MS, (y - self.y) / LINEAR_INTERPOLATION_MS);
        }
    }

    pub fn warp_to(&mut self, x: f64, y: f64) {
        self.target = (x, y);
        self.set_proxy_x(x);
        self.y = y;
    }

    pub fn set_pan(&mut self, pan_x: f64) {
        if self.pan_x != pan_x {
            self.pan_x = pan_x;
            let (x, y) = self.target;
            self.warp_to(x, y);
        }
    }

    pub fn update(&mut self, dt_ms: f64) {
        self.time_ms += dt_ms;
        if self.proxy_x != self.target.0 || self.y != self.target.1 {
            let elapsed = self.time_ms - self.move_start;
            if elapsed < LINEAR_INTERPOLATION_MS && elapsed > 0.0 {
                self.set_proxy_x((self.start.0 + elapsed * self.speed.0).trunc());
                self.y = (self.start.1 + elapsed * self.speed.1).trunc();
            } else {
                self.set_proxy_x(self.target.0);
                self.y = self.target.1;
            }
        }
        if self.time_ms > LINEAR_INTERPOLATION_MS && !self.visible {
            self.visible = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appears_after_the_interpolation_time() {
        let mut m = Motion::new(100.0, false);
        m.warp_to(10.0, 20.0);
        m.update(100.0);
        assert!(!m.visible);
        m.update(60.0);
        assert!(m.visible);
    }

    #[test]
    fn moves_linearly_and_truncates() {
        let mut m = Motion::new(100.0, false);
        m.warp_to(0.0, 100.0);
        m.update(16.0);
        m.move_to(0.0, 70.0);
        m.update(50.0);
        assert_eq!(m.y, 90.0);
        m.update(50.0);
        assert_eq!(m.y, 80.0);
        m.update(60.0);
        assert_eq!(m.y, 70.0);
    }

    #[test]
    fn pans_with_the_room() {
        let mut m = Motion::new(100.0, false);
        m.warp_to(40.0, 0.0);
        m.set_pan(12.0);
        assert_eq!(m.x, 52.0);
    }

    #[test]
    fn border_limited_clamps_to_the_desktop_margins() {
        let mut m = Motion::new(100.0, true);
        m.stage_width = 800.0;
        m.warp_to(10.0, 0.0);
        assert_eq!(m.x, DESKTOP_MARGIN_LEFT);
        assert!(m.hit_margin);
        m.warp_to(700.0, 0.0);
        assert_eq!(m.x, 800.0 - DESKTOP_MARGIN_RIGHT - 100.0);
        m.warp_to(300.0, 0.0);
        assert!(!m.hit_margin);
    }
}
