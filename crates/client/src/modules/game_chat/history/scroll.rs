use super::smooth::{SmoothScroller, Step};

const SPRINGBACK_DURATION_MS: f64 = 180.0;
const AUTO_SCROLL_TO_LATEST_DURATION_MS: f64 = 140.0;
const SPRINGBACK_MIN_VISIBLE_TOP: i32 = 200;
const SPRINGBACK_MIN_VISIBLE_BOTTOM: i32 = 200;
const MOST_RECENT_HISTORY_BOTTOM_PADDING_THRESHOLD: i32 = 100;
pub const ENTRY_DEFAULT_BOTTOM_PADDING: i32 = 100;
const WHEEL_SCROLL_STEP: f64 = 200.0;
const WHEEL_FPS: f64 = 60.0;
const THUMB_MIN: i32 = 5;
const THUMB_INSET: i32 = 2;

#[derive(Debug, Clone, Copy)]
struct Tween {
    from: i32,
    to: i32,
    elapsed: f64,
    duration: f64,
}

impl Tween {
    fn advance(&mut self, dt: f64) -> (i32, bool) {
        self.elapsed += dt;
        let t = (self.elapsed / self.duration).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let value = (self.from as f64 + (self.to - self.from) as f64 * eased).round() as i32;
        if t >= 1.0 { (self.to, true) } else { (value, false) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    History { start_y: i32, start_top: i32 },
    Thumb { start_y: i32, start_top: i32 },
}

#[derive(Debug, Clone)]
pub struct ScrollView {
    pub top_y: i32,
    pub viewport_h: i32,
    pub active: bool,
    springback: Option<Tween>,
    autoscroll: Option<Tween>,
    most_recent: bool,
    most_recent_padding: i32,
    drag: Option<Drag>,
    smooth: SmoothScroller,
}

impl Default for ScrollView {
    fn default() -> Self {
        Self {
            top_y: 0,
            viewport_h: 0,
            active: false,
            springback: None,
            autoscroll: None,
            most_recent: false,
            most_recent_padding: ENTRY_DEFAULT_BOTTOM_PADDING,
            drag: None,
            smooth: SmoothScroller::new(WHEEL_SCROLL_STEP, WHEEL_FPS),
        }
    }
}

impl ScrollView {
    pub fn set_viewport(&mut self, height: i32, bh: i32) {
        self.viewport_h = height;
        if self.most_recent {
            self.most_recent_padding = self.current_padding(bh);
        }
    }

    fn set_top(&mut self, value: i32) {
        let delta = value - self.top_y;
        self.top_y = value;
        self.smooth.adjust_start(delta as f64);
    }

    pub fn scroll_to_bottom(&mut self, bh: i32) {
        self.set_top(bh - self.viewport_h + ENTRY_DEFAULT_BOTTOM_PADDING);
        self.most_recent = true;
        self.most_recent_padding = ENTRY_DEFAULT_BOTTOM_PADDING;
        self.autoscroll = None;
    }

    pub fn is_most_recent_mode(&self, bh: i32) -> bool {
        self.most_recent || self.viewing_most_recent(bh)
    }

    pub fn entry_added(&mut self, bh: i32) {
        if self.active && self.most_recent {
            self.springback = None;
            let target = bh - self.viewport_h + self.most_recent_padding;
            self.autoscroll = (target != self.top_y).then_some(Tween {
                from: self.top_y,
                to: target,
                elapsed: 0.0,
                duration: AUTO_SCROLL_TO_LATEST_DURATION_MS,
            });
        }
    }

    pub fn begin_user_interaction(&mut self, end_wheel: bool) {
        self.most_recent = false;
        self.springback = None;
        self.autoscroll = None;
        if end_wheel {
            self.smooth.stop();
        }
    }

    pub fn deactivate_scrolling(&mut self) {
        self.drag = None;
        self.smooth.stop();
        self.springback = None;
        self.autoscroll = None;
    }

    pub fn update(&mut self, dt_ms: f64, now_ms: f64, bh: i32) {
        if let Some(tween) = self.autoscroll.as_mut() {
            let (value, done) = tween.advance(dt_ms);
            self.set_top(value);
            if done {
                self.autoscroll = None;
            }
        }
        if let Some(tween) = self.springback.as_mut() {
            let (value, done) = tween.advance(dt_ms);
            self.set_top(value);
            if done {
                self.springback = None;
            }
        }
        let step = self.smooth.tick(now_ms);
        self.apply_smooth(step, bh);
    }

    fn apply_smooth(&mut self, step: Step, bh: i32) {
        if let Some(position) = step.position {
            self.top_y = position.round() as i32;
        }
        if step.completed && self.drag.is_none() {
            self.start_springback_if_needed(bh);
        }
    }

    pub fn wheel(&mut self, delta: f64, now_ms: f64, bh: i32) {
        self.begin_user_interaction(false);
        let step = self.smooth.scroll_with_wheel(delta, now_ms, self.top_y as f64);
        self.apply_smooth(step, bh);
    }

    pub fn press_history(&mut self, y: i32) {
        self.begin_user_interaction(true);
        self.drag = Some(Drag::History { start_y: y, start_top: self.top_y });
    }

    pub fn press_thumb(&mut self, y: i32) {
        self.begin_user_interaction(true);
        self.drag = Some(Drag::Thumb { start_y: y, start_top: self.top_y });
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn moved(&mut self, y: i32, bh: i32, track_h: i32) {
        match self.drag {
            Some(Drag::History { start_y, start_top }) => self.set_top(start_top - (y - start_y)),
            Some(Drag::Thumb { start_y, start_top }) if track_h > 0 => {
                let ratio = bh as f64 / track_h as f64;
                self.set_top((start_top as f64 + (y - start_y) as f64 * ratio) as i32);
            }
            _ => {}
        }
    }

    pub fn release(&mut self, y: i32, bh: i32) -> bool {
        let clicked = matches!(self.drag, Some(Drag::History { start_y, .. }) if (y - start_y).abs() < 1);
        if self.drag.take().is_some() {
            self.start_springback_if_needed(bh);
        }
        clicked
    }

    pub fn start_springback_if_needed(&mut self, bh: i32) {
        self.sync_most_recent(bh);
        self.autoscroll = None;
        self.springback = self.springback_target(bh).filter(|&t| t != self.top_y).map(|to| Tween {
            from: self.top_y,
            to,
            elapsed: 0.0,
            duration: SPRINGBACK_DURATION_MS,
        });
    }

    fn sync_most_recent(&mut self, bh: i32) {
        self.most_recent = self.viewing_most_recent(bh);
        if self.most_recent {
            self.most_recent_padding = self.current_padding(bh);
        }
    }

    fn current_padding(&self, bh: i32) -> i32 {
        self.top_y - bh + self.viewport_h
    }

    fn viewing_most_recent(&self, bh: i32) -> bool {
        self.current_padding(bh) >= MOST_RECENT_HISTORY_BOTTOM_PADDING_THRESHOLD
    }

    fn springback_target(&self, bh: i32) -> Option<i32> {
        if bh <= 0 {
            return None;
        }
        let top = SPRINGBACK_MIN_VISIBLE_TOP.min(bh);
        let bottom = SPRINGBACK_MIN_VISIBLE_BOTTOM.min(bh);
        if top > 0 && self.top_y < top - self.viewport_h {
            return Some(top - self.viewport_h);
        }
        if bottom > 0 && self.top_y > bh - bottom {
            return Some(bh - bottom);
        }
        None
    }

    pub fn thumb(&self, track_h: i32, bh: i32) -> (i32, i32) {
        if bh <= 0 {
            return (THUMB_INSET, THUMB_MIN.max(track_h - 2 * THUMB_INSET));
        }
        let inner = (track_h - 2 * THUMB_INSET) as f64;
        let e = self.top_y + (self.viewport_h - track_h);
        let height = (track_h - 2 * THUMB_INSET).min(THUMB_MIN.max((inner * (track_h as f64 / bh as f64)) as i32));
        let y = (track_h - THUMB_INSET - height).min(THUMB_INSET.max((inner * (e.max(1) as f64 / bh as f64) - height as f64 / 2.0) as i32));
        (y, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(height: i32) -> ScrollView {
        ScrollView { viewport_h: height, active: true, ..ScrollView::default() }
    }

    #[test]
    fn opening_scrolls_to_the_bottom_with_padding() {
        let mut v = view(500);
        v.scroll_to_bottom(1200);
        assert_eq!(v.top_y, 1200 - 500 + 100);
        assert!(v.is_most_recent_mode(1200));
    }

    #[test]
    fn new_entries_auto_scroll_while_following_the_latest() {
        let mut v = view(500);
        v.scroll_to_bottom(1000);
        v.entry_added(1040);
        v.update(70.0, 0.0, 1040);
        assert!(v.top_y > 600 && v.top_y < 640);
        v.update(100.0, 0.0, 1040);
        assert_eq!(v.top_y, 640);
    }

    #[test]
    fn dragging_past_the_top_springs_back() {
        let mut v = view(500);
        v.scroll_to_bottom(1000);
        v.press_history(300);
        v.moved(1300, 1000, 500);
        assert_eq!(v.top_y, 600 - 1000);
        assert!(!v.release(1300, 1000));
        v.update(1000.0, 0.0, 1000);
        assert_eq!(v.top_y, 200 - 500);
        assert!(!v.is_most_recent_mode(1000));
    }

    #[test]
    fn a_still_press_is_a_click() {
        let mut v = view(500);
        v.press_history(120);
        assert!(v.release(120, 0));
        v.press_thumb(120);
        assert!(!v.release(120, 0));
    }

    #[test]
    fn the_thumb_tracks_the_view_within_the_track() {
        let v = ScrollView { top_y: 0, ..view(400) };
        assert_eq!(v.thumb(400, 0), (2, 396));
        assert_eq!(v.thumb(400, 1600), (2, 99));
        let bottom = ScrollView { top_y: 1600, ..view(400) };
        assert_eq!(bottom.thumb(400, 1600), (299, 99));
    }
}
