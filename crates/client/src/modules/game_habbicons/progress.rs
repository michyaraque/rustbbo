use ui::layout::Node;

const ACCELERATION_PER_MS: f64 = 1e-5;
const MAX_SPEED_PER_MS: f64 = 0.003;
const VALUE_EPSILON: f64 = 1e-4;
const MAX_STEP_MS: f64 = 8.0;
const COLOR_TRANSITION_MS: f64 = 250.0;
const INCOMPLETE_COLOR: u32 = 5548264;
const COMPLETE_COLOR: u32 = 7915868;
const CAP_OVERSHOOT: i32 = 4;

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AnimatedScalar {
    last_ms: f64,
    speed: f64,
    target: f64,
    value: f64,
}

impl AnimatedScalar {
    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn snap_to(&mut self, value: f64, now: f64) {
        *self = Self { last_ms: now, speed: 0.0, target: value, value };
    }

    pub fn set_target(&mut self, target: f64, now: f64) {
        self.update(now);
        self.target = target;
        self.last_ms = now;
        let delta = self.target - self.value;
        let direction = if delta.abs() <= VALUE_EPSILON { 0.0 } else { sign(delta) };
        if direction == 0.0 {
            self.settle();
            return;
        }
        self.speed = direction * self.speed.abs().min(MAX_SPEED_PER_MS);
    }

    fn settled(&self) -> bool {
        (self.target - self.value).abs() <= VALUE_EPSILON && self.speed.abs() <= VALUE_EPSILON
    }

    fn settle(&mut self) {
        self.value = self.target;
        self.speed = 0.0;
    }

    pub fn update(&mut self, now: f64) -> bool {
        let mut left = (now - self.last_ms).max(0.0);
        if left <= 0.0 || self.settled() {
            self.last_ms = now;
            return false;
        }
        let before = self.value;
        while left > 0.0 && !self.settled() {
            let step = left.min(MAX_STEP_MS);
            self.integrate(step);
            left -= step;
        }
        self.last_ms = now;
        self.value != before
    }

    fn acceleration(&self, direction: f64) -> f64 {
        let along = self.speed * direction;
        if along < 0.0 {
            direction * ACCELERATION_PER_MS
        } else if along * along / (2.0 * ACCELERATION_PER_MS) >= (self.target - self.value).abs() {
            -direction * ACCELERATION_PER_MS
        } else if along >= MAX_SPEED_PER_MS {
            0.0
        } else {
            direction * ACCELERATION_PER_MS
        }
    }

    fn integrate(&mut self, dt: f64) {
        let delta = self.target - self.value;
        let direction = sign(delta);
        if direction == 0.0 || delta.abs() <= VALUE_EPSILON {
            self.settle();
            return;
        }
        let a = self.acceleration(direction);
        let next = self.value + self.speed * dt + 0.5 * a * dt * dt;
        let mut speed = self.speed + a * dt;
        if sign(self.target - next) != direction || (self.target - next).abs() <= VALUE_EPSILON {
            self.settle();
            return;
        }
        if speed.abs() > MAX_SPEED_PER_MS {
            speed = sign(speed) * MAX_SPEED_PER_MS;
        }
        if self.speed != 0.0 && sign(speed) != sign(self.speed) && sign(a) != direction {
            speed = 0.0;
        }
        self.value = next;
        self.speed = speed;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AnimatedColor {
    source: u32,
    start_ms: f64,
    target: u32,
    value: u32,
}

fn channel(from: u32, to: u32, shift: u32, t: f64) -> u32 {
    let (a, b) = (((from >> shift) & 255) as f64, ((to >> shift) & 255) as f64);
    (a + (b - a) * t).round() as u32
}

impl AnimatedColor {
    pub fn value(&self) -> u32 {
        self.value
    }

    pub fn snap_to(&mut self, color: u32, now: f64) {
        let color = color & 0xFF_FFFF;
        *self = Self { source: color, start_ms: now, target: color, value: color };
    }

    pub fn set_target(&mut self, color: u32, now: f64) {
        let color = color & 0xFF_FFFF;
        if color != self.target {
            self.update(now);
            self.source = self.value;
            self.start_ms = now;
            self.target = color;
        }
    }

    pub fn update(&mut self, now: f64) -> bool {
        let before = self.value;
        if now >= self.start_ms + COLOR_TRANSITION_MS {
            self.value = self.target;
            return before != self.value;
        }
        let t = ((now - self.start_ms) / COLOR_TRANSITION_MS).max(0.0);
        self.value = (channel(self.source, self.target, 16, t) << 16)
            | (channel(self.source, self.target, 8, t) << 8)
            | channel(self.source, self.target, 0, t);
        before != self.value
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProgressBar {
    ratio: AnimatedScalar,
    color: AnimatedColor,
    time_ms: f64,
    max_width: i32,
}

impl ProgressBar {
    pub fn new(container: &Node) -> Self {
        let mut color = AnimatedColor::default();
        color.snap_to(INCOMPLETE_COLOR, 0.0);
        Self { ratio: AnimatedScalar::default(), color, time_ms: 0.0, max_width: container.rect.w }
    }

    pub fn set_ratio(&mut self, ratio: f64, animate: bool) {
        let ratio = ratio.clamp(0.0, 1.0);
        if animate {
            self.ratio.set_target(ratio, self.time_ms);
        } else {
            self.ratio.snap_to(ratio, self.time_ms);
        }
        self.sync_color(animate);
    }

    fn sync_color(&mut self, animate: bool) {
        let color = if self.ratio.value() >= 1.0 { COMPLETE_COLOR } else { INCOMPLETE_COLOR };
        if animate {
            self.color.set_target(color, self.time_ms);
        } else {
            self.color.snap_to(color, self.time_ms);
        }
    }

    pub fn update(&mut self, dt_ms: f64) -> bool {
        self.time_ms += dt_ms;
        let mut changed = self.ratio.update(self.time_ms);
        self.sync_color(true);
        changed |= self.color.update(self.time_ms);
        changed
    }

    pub fn apply(&self, container: &mut Node) {
        let width = ((self.max_width as f64 * self.ratio.value()).round() as i32).clamp(0, self.max_width);
        let cap = if width >= self.max_width - CAP_OVERSHOOT { self.max_width } else { width + CAP_OVERSHOOT };
        let Some(progress) = container.find_mut("progress") else { return };
        progress.rect.w = width;
        progress.visible = width > 0;
        if let Some(fill) = progress.find_mut("fill") {
            fill.rect.w = cap.max(0);
            fill.color = Some(self.color.value());
        }
        if let Some(highlight) = progress.find_mut("highlight") {
            highlight.rect.w = (cap - 2).max(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_eases_towards_its_target_and_settles() {
        let mut s = AnimatedScalar::default();
        s.snap_to(0.0, 0.0);
        s.set_target(1.0, 0.0);
        assert!(s.update(100.0));
        let mid = s.value();
        assert!(mid > 0.0 && mid < 1.0);
        s.update(5000.0);
        assert_eq!(s.value(), 1.0);
    }

    #[test]
    fn colors_blend_over_the_transition() {
        let mut c = AnimatedColor::default();
        c.snap_to(0x000000, 0.0);
        c.set_target(0x0000FF, 0.0);
        c.update(125.0);
        assert_eq!(c.value(), 0x000080);
        c.update(250.0);
        assert_eq!(c.value(), 0x0000FF);
    }
}
