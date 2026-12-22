use crate::content::localization::Params;
use ui::layout::Node;

pub const CONTAINER: &str = "progress_bar_cont";
const CONTAINER_SPACING: i32 = 10;
const TEXT_X_OFFSET: i32 = 3;
const STEP_DIVISOR: f64 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressBar {
    width: i32,
    has_frame: bool,
    current: i32,
    max: i32,
    start_of_level: i32,
    item: i64,
    start_width: f64,
    shown_width: f64,
    updating: bool,
    pub visible: bool,
}

pub fn attach(parent: &mut Node, template: &Node, at: (i32, i32), width: i32) {
    if parent.find(CONTAINER).is_some() {
        return;
    }
    let mut container = template.clone();
    container.rect.x = at.0;
    container.rect.y = at.1;
    container.rect.w = width + CONTAINER_SPACING;
    parent.children.push(container);
}

impl ProgressBar {
    pub fn new(width: i32, has_frame: bool) -> Self {
        Self {
            width,
            has_frame,
            current: 0,
            max: 0,
            start_of_level: 0,
            item: 0,
            start_width: 0.0,
            shown_width: 0.0,
            updating: false,
            visible: true,
        }
    }

    fn width_of(&self, amount: i32) -> f64 {
        if self.max <= 0 { 0.0 } else { ((self.width as f64 * amount as f64) / self.max as f64).round().max(0.0) }
    }

    pub fn refresh(&mut self, current: i32, max: i32, item: i64, start_of_level: i32) {
        let changed = item != self.item || max != self.max;
        self.max = max;
        self.current = current;
        self.start_width = self.shown_width;
        self.item = item;
        self.start_of_level = start_of_level;
        if changed {
            self.shown_width = self.width_of(self.current);
        }
        self.updating = true;
        self.step(0.0);
    }

    pub fn updating(&self) -> bool {
        self.updating
    }

    pub fn step(&mut self, elapsed_ms: f32) {
        if !self.updating {
            return;
        }
        let target = self.width_of(self.current);
        if self.shown_width != target {
            let delta = target - self.shown_width;
            let step = (elapsed_ms as f64 / STEP_DIVISOR * delta.abs().sqrt().round()).max(1.0);
            self.shown_width =
                if self.shown_width < target { target.min(self.shown_width + step) } else { target.max(self.shown_width - step) };
        }
        self.updating = self.shown_width != target;
    }

    fn blend(&self) -> f32 {
        let target = self.width_of(self.current);
        let span = target - self.start_width;
        if span == 0.0 { 1.0 } else { (1.0 - (target - self.shown_width) / span) as f32 }
    }

    pub fn amounts(&self) -> (i32, i32) {
        let shown = if self.updating { ((self.shown_width / self.width as f64) * self.max as f64).round() as i32 } else { self.current };
        (shown + self.start_of_level, self.max + self.start_of_level)
    }

    pub fn apply(&self, parent: &mut Node, template: &str) {
        let Some(bar) = parent.find_mut(CONTAINER) else { return };
        bar.visible = self.visible;
        let fill_x = bar.find("bar_a_c").map_or(0, |n| n.rect.x);
        for name in ["bar_l", "bar_c", "bar_r"] {
            if let Some(n) = bar.find_mut(name) {
                n.visible = self.has_frame;
            }
        }
        if self.has_frame {
            if let Some(n) = bar.find_mut("bar_c") {
                n.rect.w = self.width;
            }
            if let Some(n) = bar.find_mut("bar_r") {
                n.rect.x = self.width + fill_x;
            }
        }
        let filled = self.shown_width >= 0.0;
        let shown = self.shown_width.trunc() as i32;
        for name in ["bar_a_bkg", "bar_a_c", "bar_a_r"] {
            if let Some(n) = bar.find_mut(name) {
                n.visible = filled;
            }
        }
        if filled {
            if let Some(n) = bar.find_mut("bar_a_c") {
                n.blend = self.blend();
                n.rect.w = shown;
            }
            let right = bar.find_mut("bar_a_r").map(|n| {
                n.rect.x = shown + fill_x;
                n.rect.x + n.rect.w
            });
            if let (Some(right), Some(n)) = (right, bar.find_mut("bar_a_bkg")) {
                n.rect.w = right - fill_x;
            }
        }
        let (progress, limit) = self.amounts();
        if let Some(text) = bar.find_mut("progress_txt") {
            text.caption = template.fill_param("progress", &progress.to_string()).fill_param("limit", &limit.to_string());
        }
    }

    pub fn center_text(&self, parent: &mut Node) {
        let Some(bar) = parent.find_mut(CONTAINER) else { return };
        let fill_x = bar.find("bar_a_c").map_or(0, |n| n.rect.x);
        if let Some(text) = bar.find_mut("progress_txt") {
            text.rect.x = TEXT_X_OFFSET + fill_x + (self.width - text.rect.w) / 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_item_jumps_and_a_gain_animates_towards_the_target() {
        let mut bar = ProgressBar::new(180, true);
        bar.refresh(5, 10, 10_003, 20);
        assert_eq!((bar.shown_width, bar.updating()), (90.0, false));
        assert_eq!(bar.amounts(), (25, 30));
        bar.refresh(10, 10, 10_003, 20);
        assert_eq!(bar.shown_width, 91.0);
        assert!(bar.updating());
        bar.step(16.0);
        assert_eq!(bar.shown_width, 95.5);
        bar.step(320.0);
        assert_eq!(bar.shown_width, 180.0);
        assert!(!bar.updating());
        assert_eq!(bar.amounts(), (30, 30));
    }

    #[test]
    fn empty_limits_draw_nothing() {
        let mut bar = ProgressBar::new(246, true);
        bar.refresh(0, 0, 0, 0);
        assert_eq!((bar.shown_width, bar.blend()), (0.0, 1.0));
    }
}
