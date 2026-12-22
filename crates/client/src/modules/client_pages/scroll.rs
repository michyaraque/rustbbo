use ui::smooth::{SmoothScroller, Step};

pub const STEP: f64 = 15.0;
pub const WHEEL_DELTA: f64 = 120.0 / 40.0;
const BAR_WHEEL_MS: f64 = 200.0;
const BAR_WHEEL_FPS: f64 = 60.0;
const BAR_SCROLL_STEP: f64 = 0.1;
const DEFAULT_SCROLL_STEP: f64 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextScroll {
    pub line: usize,
    pub fraction: f64,
    wheel_rest: f64,
}

impl Default for TextScroll {
    fn default() -> Self {
        Self { line: 1, fraction: 0.0, wheel_rest: 0.0 }
    }
}

impl TextScroll {
    fn set_line(&mut self, target: f64, max_lines: usize) {
        let line = (target.trunc().min(max_lines as f64)).max(1.0) as usize;
        if line != self.line {
            self.line = line;
            self.fraction = if max_lines > 1 { (line - 1) as f64 / (max_lines - 1) as f64 } else { 0.0 };
        }
    }

    pub fn set_fraction(&mut self, fraction: f64, max_lines: usize) {
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction > self.fraction {
            self.fraction = fraction;
            self.set_line((self.line as f64).max(fraction * max_lines as f64 + 1.0), max_lines);
        } else if fraction < self.fraction {
            self.fraction = fraction;
            self.set_line((self.line as f64).min(fraction * max_lines as f64 - 1.0), max_lines);
        }
    }

    pub fn step(&mut self, pixels: f64, max_scroll: f64, max_lines: usize) {
        if max_scroll > 0.0 {
            self.set_fraction(self.fraction + pixels / max_scroll, max_lines);
        }
    }

    pub fn wheel(&mut self, delta: f64, max_lines: usize) {
        if max_lines <= 1 || delta == 0.0 {
            return;
        }
        let rest = self.wheel_rest - delta;
        let lines = rest.trunc();
        let line = (self.line as f64 + lines).clamp(1.0, max_lines as f64) as usize;
        self.wheel_rest = if (line == 1 && rest < 0.0) || (line == max_lines && rest > 0.0) { 0.0 } else { rest - lines };
        self.line = line;
        self.fraction = (line - 1) as f64 / (max_lines - 1) as f64;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone)]
pub struct BarWheel(SmoothScroller);

impl Default for BarWheel {
    fn default() -> Self {
        Self(SmoothScroller::normalized(BAR_WHEEL_MS, BAR_WHEEL_FPS, STEP * BAR_SCROLL_STEP / DEFAULT_SCROLL_STEP))
    }
}

impl BarWheel {
    pub fn scroll(&mut self, scroll: &mut TextScroll, delta: f64, now_ms: f64, max_lines: usize) {
        let step = self.0.scroll_with_wheel(delta, now_ms, scroll.fraction);
        self.apply(scroll, step, max_lines);
    }

    pub fn tick(&mut self, scroll: &mut TextScroll, now_ms: f64, max_lines: usize) {
        let step = self.0.tick(now_ms);
        self.apply(scroll, step, max_lines);
    }

    pub fn is_running(&self) -> bool {
        self.0.is_running()
    }

    pub fn follow(&mut self, moved: f64) {
        self.0.adjust_start(moved);
    }

    fn apply(&mut self, scroll: &mut TextScroll, step: Step, max_lines: usize) {
        if let Some(position) = step.position {
            scroll.set_fraction(position, max_lines);
            self.follow(scroll.fraction - position);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrollbar_moves_snap_the_field_to_whole_lines() {
        let mut s = TextScroll::default();
        s.step(STEP, 100.0, 11);
        assert_eq!(s.line, 2);
        assert_eq!(s.fraction, 0.1);
        s.step(-STEP, 100.0, 11);
        assert_eq!((s.line, s.fraction), (1, 0.0));
        s.set_fraction(2.0, 11);
        assert_eq!((s.line, s.fraction), (11, 1.0));
    }

    #[test]
    fn the_wheel_over_the_bar_eases_through_the_lines() {
        let (mut wheel, mut scroll) = (BarWheel::default(), TextScroll::default());
        wheel.scroll(&mut scroll, -WHEEL_DELTA, 0.0, 101);
        assert!(scroll.line < 19);
        wheel.tick(&mut scroll, 100.0, 101);
        let middle = scroll.line;
        wheel.tick(&mut scroll, 400.0, 101);
        assert!(middle > 1 && scroll.line > middle);
        assert!((17..=21).contains(&scroll.line), "{}", scroll.line);
        assert!(!wheel.is_running());
    }

    #[test]
    fn the_wheel_scrolls_by_lines_and_keeps_its_remainder() {
        let mut s = TextScroll::default();
        s.wheel(-WHEEL_DELTA, 10);
        assert_eq!(s.line, 4);
        s.wheel(WHEEL_DELTA * 5.0, 10);
        assert_eq!((s.line, s.fraction), (1, 0.0));
        s.wheel(-1.0, 1);
        assert_eq!(s.line, 1);
    }
}
