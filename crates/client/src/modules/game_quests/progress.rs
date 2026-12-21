use ui::layout::Node;

use super::locale::Locale;
use super::nodes;

const PROGRESS_TEXT_X_OFFSET: i32 = 3;
pub const CONTAINER_SPACING: i32 = 10;
const STEP_DIVISOR: f64 = 32.0;
const FRAME: [&str; 3] = ["bar_l", "bar_c", "bar_r"];
const TEXT: &str = "progress_txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Amount,
    Percentage,
}

#[derive(Debug, Clone)]
pub struct ProgressBar {
    width: i32,
    reading: Reading,
    key: &'static str,
    has_frame: bool,
    current: i32,
    max: i32,
    score_at_start: i32,
    item_id: i64,
    start_width: f64,
    current_width: f64,
    update: bool,
}

impl ProgressBar {
    pub fn new(width: i32, key: &'static str, has_frame: bool) -> Self {
        Self {
            width,
            reading: Reading::Amount,
            key,
            has_frame,
            current: 0,
            max: 0,
            score_at_start: 0,
            item_id: 0,
            start_width: 0.0,
            current_width: 0.0,
            update: false,
        }
    }

    pub fn reading(mut self, reading: Reading) -> Self {
        self.reading = reading;
        self
    }

    pub fn is_moving(&self) -> bool {
        self.update
    }

    pub fn attach(template: &Node, parent: &mut Node, at: (i32, i32), width: i32) {
        if parent.find("progress_bar_cont").is_some() {
            return;
        }
        let mut bar = template.clone();
        bar.rect.x = at.0;
        bar.rect.y = at.1;
        bar.rect.w = width + CONTAINER_SPACING;
        parent.children.push(bar);
    }

    pub fn refresh(&mut self, amount: i32, max: i32, item_id: i64, score_at_start: i32) {
        let changed = item_id != self.item_id || max != self.max;
        self.max = max;
        self.current = amount;
        self.start_width = self.current_width;
        self.item_id = item_id;
        self.score_at_start = score_at_start;
        if changed {
            self.current_width = self.target(amount);
        }
        self.update = true;
        self.step(0.0);
    }

    fn target(&self, amount: i32) -> f64 {
        if self.max <= 0 { 0.0 } else { ((self.width as f64 * amount as f64) / self.max as f64).round().max(0.0) }
    }

    pub fn step(&mut self, dt_ms: f64) {
        if !self.update {
            return;
        }
        let target = self.target(self.current);
        if self.current_width != target {
            let diff = target - self.current_width;
            let step = (dt_ms / STEP_DIVISOR * diff.abs().sqrt().round()).max(1.0);
            self.current_width =
                if self.current_width < target { target.min(self.current_width + step) } else { target.max(self.current_width - step) };
        }
    }

    pub fn apply(&mut self, root: &mut Node, locale: &Locale) {
        if !self.update {
            return;
        }
        let target = self.target(self.current);
        for name in FRAME {
            nodes::show(root, name, self.has_frame);
        }
        let bar_x = nodes::rect(root, "bar_a_c").map_or(0, |r| r.x);
        if self.has_frame {
            nodes::with(root, "bar_c", |n| n.rect.w = self.width);
            nodes::with(root, "bar_r", |n| n.rect.x = self.width + bar_x);
        }
        let filled = self.current_width >= 0.0;
        for name in ["bar_a_bkg", "bar_a_c", "bar_a_r"] {
            nodes::show(root, name, filled);
        }
        if filled {
            let span = target - self.start_width;
            let width = self.current_width.trunc() as i32;
            nodes::with(root, "bar_a_c", |n| {
                n.blend = if span == 0.0 { 1.0 } else { (1.0 - (target - self.current_width) / span) as f32 };
                n.rect.w = width;
            });
            let right = nodes::with(root, "bar_a_r", |n| {
                n.rect.x = width + bar_x;
                n.rect.x + n.rect.w
            });
            if let Some(right) = right {
                nodes::with(root, "bar_a_bkg", |n| n.rect.w = right - bar_x);
            }
        }
        self.update = self.current_width != target;
        let shown = if self.update { ((self.current_width / self.width as f64) * self.max as f64).round() as i32 } else { self.current };
        let progress = match self.reading {
            Reading::Amount => shown + self.score_at_start,
            Reading::Percentage => (i64::from(shown) * 100 / i64::from(self.max.max(1))) as i32,
        };
        let progress = progress.to_string();
        let limit = (self.max + self.score_at_start).to_string();
        let text = locale.with(self.key, self.key, &[("progress", &progress), ("limit", &limit)]);
        nodes::caption(root, TEXT, &text);
    }

    pub fn place_text(&self, root: &mut Node) {
        let bar_x = nodes::rect(root, "bar_a_c").map_or(0, |r| r.x);
        let width = self.width;
        nodes::with(root, TEXT, |n| n.rect.x = PROGRESS_TEXT_X_OFFSET + bar_x + (width - n.rect.w) / 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_grows_towards_the_target_width() {
        let mut bar = ProgressBar::new(162, "k", false);
        bar.refresh(50, 100, 7, 0);
        assert_eq!(bar.current_width, 81.0);
        bar.refresh(100, 100, 7, 0);
        assert_eq!(bar.current_width, 82.0);
        bar.step(16.0);
        assert_eq!(bar.current_width, 82.0 + 0.5 * 9.0);
        for _ in 0..100 {
            bar.step(16.0);
        }
        assert_eq!(bar.current_width, 162.0);
    }
}
