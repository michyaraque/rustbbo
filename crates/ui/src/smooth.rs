const DEFAULT_SCROLL_STEP: f64 = 25.0;
const INVERSE_DELTA_RAMP_START_PX: f64 = 120.0;
const INVERSE_DELTA_RAMP_END_PX: f64 = 480.0;
const INVERSE_DELTA_MIN_DURATION_SCALE: f64 = 0.5;
const VELOCITY_BOUND_FUDGE: f64 = 2.5;
const EPSILON: f64 = 0.01;
const CURVE_X1: f64 = 0.42;
const CURVE_X2: f64 = 0.58;
const CURVE_Y2: f64 = 1.0;
const MAX_SLOPE: f64 = 1e3;
const NEWTON_ITERATIONS: usize = 4;
const BINARY_SEARCH_ITERATIONS: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Step {
    pub position: Option<f64>,
    pub completed: bool,
}

#[derive(Debug, Clone)]
pub struct SmoothScroller {
    step: f64,
    max_ms: f64,
    min_ms: f64,
    frame_ms: f64,
    running: bool,
    initial: f64,
    target: f64,
    start: f64,
    end: f64,
    control_y1: f64,
    bounded: bool,
}

impl SmoothScroller {
    pub fn new(max_duration_ms: f64, fps: f64) -> Self {
        Self {
            step: DEFAULT_SCROLL_STEP,
            max_ms: max_duration_ms,
            min_ms: max_duration_ms * INVERSE_DELTA_MIN_DURATION_SCALE,
            frame_ms: 1000.0 / fps,
            running: false,
            initial: 0.0,
            target: 0.0,
            start: 0.0,
            end: 0.0,
            control_y1: 0.0,
            bounded: false,
        }
    }

    pub fn normalized(max_duration_ms: f64, fps: f64, step: f64) -> Self {
        Self { step, bounded: true, ..Self::new(max_duration_ms, fps) }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    fn clamp(&self, position: f64) -> f64 {
        if self.bounded { position.clamp(0.0, 1.0) } else { position }
    }

    pub fn adjust_start(&mut self, delta: f64) {
        if self.running && delta.is_finite() && delta != 0.0 {
            self.initial = self.clamp(self.initial + delta);
            self.target = self.clamp(self.target + delta);
        }
    }

    pub fn scroll_with_wheel(&mut self, delta: f64, now: f64, position: f64) -> Step {
        let r = -delta * self.step;
        if !r.is_finite() || r == 0.0 {
            return Step::default();
        }
        let o = self.clamp((if self.running { self.target } else { position }) + r);
        if (o - position).abs() < EPSILON && (!self.running || (o - self.target).abs() < EPSILON) {
            self.stop();
            return Step { position: (o != position).then_some(o), completed: false };
        }
        if self.running {
            self.update_target(now, o);
        } else {
            self.start_animation(now, position, o);
        }
        if self.end <= self.start {
            return self.complete();
        }
        self.running = true;
        self.apply_at(now + self.frame_ms)
    }

    pub fn tick(&mut self, now: f64) -> Step {
        if !self.running { Step::default() } else { self.apply_at(now) }
    }

    pub fn stop(&mut self) {
        self.stop_internal();
    }

    fn complete(&mut self) -> Step {
        let position = (self.end > self.start).then_some(self.target);
        let completed = self.running;
        self.stop_internal();
        Step { position, completed }
    }

    fn stop_internal(&mut self) {
        self.running = false;
        self.start = 0.0;
        self.end = 0.0;
        self.initial = 0.0;
        self.target = 0.0;
        self.control_y1 = 0.0;
    }

    fn apply_at(&mut self, at: f64) -> Step {
        let value = self.value_at(at);
        if at >= self.end || self.end - self.start <= EPSILON {
            let done = self.complete();
            return Step { position: done.position.or(Some(value)), completed: done.completed };
        }
        Step { position: Some(value), completed: false }
    }

    fn start_animation(&mut self, now: f64, from: f64, to: f64) {
        self.initial = from;
        self.target = to;
        self.control_y1 = 0.0;
        self.start = now;
        self.end = now + self.inverse_delta_duration(self.target - self.initial);
    }

    fn update_target(&mut self, now: f64, to: f64) {
        if (self.target - to).abs() < EPSILON {
            self.target = to;
            return;
        }
        let current = self.value_at(now);
        let distance = to - current;
        if distance.abs() < EPSILON || self.end - self.start <= EPSILON {
            if distance.abs() < EPSILON {
                (self.initial, self.target, self.start, self.end) = (current, to, now, now);
            } else {
                self.start_animation(now, current, to);
            }
            return;
        }
        let velocity = self.velocity(now);
        let duration = self.inverse_delta_duration(distance).min(velocity_bound(distance, velocity));
        if !duration.is_finite() || duration < EPSILON {
            (self.initial, self.target, self.start, self.end) = (current, to, now, now);
            return;
        }
        let slope = (velocity * (duration / distance)).clamp(-MAX_SLOPE, MAX_SLOPE);
        self.control_y1 = slope * CURVE_X1;
        (self.initial, self.target, self.start, self.end) = (current, to, now, now + duration);
    }

    fn inverse_delta_duration(&self, delta: f64) -> f64 {
        let distance = delta.abs();
        let mut duration = self.max_ms;
        if distance > INVERSE_DELTA_RAMP_START_PX {
            duration += (distance - INVERSE_DELTA_RAMP_START_PX) * (self.min_ms - self.max_ms)
                / (INVERSE_DELTA_RAMP_END_PX - INVERSE_DELTA_RAMP_START_PX);
        }
        duration.clamp(self.min_ms, self.max_ms)
    }

    fn value_at(&self, at: f64) -> f64 {
        let span = self.end - self.start;
        if span <= EPSILON || at >= self.end {
            return self.target;
        }
        if at <= self.start {
            return self.initial;
        }
        let a = bezier_value((at - self.start) / span, self.control_y1);
        self.initial + (self.target - self.initial) * a
    }

    fn velocity(&self, at: f64) -> f64 {
        let span = self.end - self.start;
        if span <= EPSILON {
            return 0.0;
        }
        let t = ((at - self.start) / span).clamp(0.0, 1.0);
        bezier_slope(t, self.control_y1) * ((self.target - self.initial) / span)
    }
}

fn velocity_bound(distance: f64, velocity: f64) -> f64 {
    if distance.abs() < EPSILON {
        return 0.0;
    }
    if velocity.abs() < EPSILON {
        return f64::MAX;
    }
    let bound = distance / velocity * VELOCITY_BOUND_FUDGE;
    if bound < 0.0 { f64::MAX } else { bound }
}

fn bezier_value(x: f64, y1: f64) -> f64 {
    let t = solve_t_for_x(x.clamp(0.0, 1.0));
    sample(t, y1, CURVE_Y2)
}

fn bezier_slope(x: f64, y1: f64) -> f64 {
    let t = solve_t_for_x(x.clamp(0.0, 1.0));
    let dx = derivative(t, CURVE_X1, CURVE_X2);
    if dx.abs() < EPSILON { 0.0 } else { derivative(t, y1, CURVE_Y2) / dx }
}

fn solve_t_for_x(x: f64) -> f64 {
    let mut t = x;
    for _ in 0..NEWTON_ITERATIONS {
        let error = sample(t, CURVE_X1, CURVE_X2) - x;
        if error.abs() < EPSILON {
            return t;
        }
        let d = derivative(t, CURVE_X1, CURVE_X2);
        if d.abs() < EPSILON {
            break;
        }
        t -= error / d;
    }
    let (mut low, mut high) = (0.0, 1.0);
    t = x;
    for _ in 0..BINARY_SEARCH_ITERATIONS {
        let value = sample(t, CURVE_X1, CURVE_X2);
        if (value - x).abs() < EPSILON {
            return t;
        }
        if value > x {
            high = t;
        } else {
            low = t;
        }
        t = (high + low) * 0.5;
    }
    t
}

fn sample(t: f64, p1: f64, p2: f64) -> f64 {
    ((curve_a(p1, p2) * t + curve_b(p1, p2)) * t + 3.0 * p1) * t
}

fn derivative(t: f64, p1: f64, p2: f64) -> f64 {
    3.0 * curve_a(p1, p2) * t * t + 2.0 * curve_b(p1, p2) * t + 3.0 * p1
}

fn curve_a(p1: f64, p2: f64) -> f64 {
    1.0 - 3.0 * p2 + 3.0 * p1
}

fn curve_b(p1: f64, p2: f64) -> f64 {
    3.0 * p2 - 6.0 * p1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_notch_eases_to_its_target_and_completes() {
        let mut s = SmoothScroller::new(200.0, 60.0);
        let first = s.scroll_with_wheel(-3.0, 1000.0, 100.0);
        assert!(s.running);
        let p = first.position.unwrap();
        assert!(p > 100.0 && p < 175.0, "{p}");
        let mid = s.tick(1100.0).position.unwrap();
        assert!(mid > p && mid < 175.0);
        let end = s.tick(1300.0);
        assert_eq!(end, Step { position: Some(175.0), completed: true });
        assert!(!s.running);
    }

    #[test]
    fn notches_during_a_scroll_extend_the_target() {
        let mut s = SmoothScroller::new(200.0, 60.0);
        s.scroll_with_wheel(3.0, 0.0, 500.0);
        let pos = s.tick(50.0).position.unwrap();
        s.scroll_with_wheel(3.0, 50.0, pos);
        assert_eq!(s.target, 350.0);
        s.adjust_start(10.0);
        assert_eq!(s.target, 360.0);
        assert_eq!(s.tick(10_000.0).position, Some(360.0));
    }

    #[test]
    fn normalized_scrolls_stop_at_both_ends() {
        let mut s = SmoothScroller::normalized(200.0, 60.0, 0.06);
        s.scroll_with_wheel(-3.0, 0.0, 0.9);
        assert_eq!(s.target, 1.0);
        assert_eq!(s.tick(300.0), Step { position: Some(1.0), completed: true });
        assert_eq!(s.scroll_with_wheel(-3.0, 400.0, 1.0), Step::default());
        assert!(!s.is_running());
    }

    #[test]
    fn long_distances_shorten_the_duration() {
        let s = SmoothScroller::new(200.0, 60.0);
        assert_eq!(s.inverse_delta_duration(75.0), 200.0);
        assert_eq!(s.inverse_delta_duration(300.0), 150.0);
        assert_eq!(s.inverse_delta_duration(1000.0), 100.0);
    }
}
