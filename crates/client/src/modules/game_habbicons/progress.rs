use ui::animation::{AnimatedColor, AnimatedScalar, Dynamics};
use ui::layout::Node;

const ACCELERATION_PER_MS: f64 = 1e-5;
const MAX_SPEED_PER_MS: f64 = 0.003;
const VALUE_EPSILON: f64 = 1e-4;
const COLOR_TRANSITION_MS: f64 = 250.0;
const INCOMPLETE_COLOR: u32 = 5548264;
const COMPLETE_COLOR: u32 = 7915868;
const CAP_OVERSHOOT: i32 = 4;

#[derive(Debug, Clone, Copy)]
pub struct ProgressBar {
    ratio: AnimatedScalar,
    color: AnimatedColor,
    time_ms: f64,
    max_width: i32,
}

impl ProgressBar {
    pub fn new(container: &Node) -> Self {
        let mut color = AnimatedColor::new(COLOR_TRANSITION_MS);
        color.snap_to(INCOMPLETE_COLOR, 0.0);
        let ratio = AnimatedScalar::new(Dynamics { acceleration: ACCELERATION_PER_MS, max_speed: MAX_SPEED_PER_MS, settle_epsilon: VALUE_EPSILON, deceleration: ACCELERATION_PER_MS });
        Self { ratio, color, time_ms: 0.0, max_width: container.rect.w }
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
            if color != self.color.target() {
                self.color.set_target(color, self.time_ms);
            }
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
