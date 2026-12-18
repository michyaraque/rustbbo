use proto::messages::NavigatorWindowPreferences;

const UPDATE_INTERVAL: f64 = 1.0;
const SAVE_INTERVAL: f64 = 5.0;
const RESULTS_MODE_ROWS: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub left_pane: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restore {
    pub x: i32,
    pub y: i32,
    pub height: i32,
    pub show_left_pane: bool,
}

#[derive(Debug)]
pub struct WindowPrefs {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    left_pane_hidden: bool,
    last_save: f64,
    clock: f64,
    next_update: f64,
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self { x: -1, y: -1, width: -1, height: -1, left_pane_hidden: false, last_save: 0.0, clock: 0.0, next_update: 0.0 }
    }
}

impl WindowPrefs {
    pub fn store(&mut self, prefs: &NavigatorWindowPreferences) {
        self.x = prefs.x;
        self.y = prefs.y;
        self.height = prefs.height;
        self.left_pane_hidden = prefs.left_pane_hidden;
    }

    pub fn created(&mut self, current: Geometry) -> Option<Restore> {
        self.last_save = self.clock;
        if self.x == -1 && self.y == -1 {
            self.x = current.x;
            self.y = current.y;
            self.width = current.width;
            self.height = current.height;
            return None;
        }
        Some(Restore { x: self.x, y: self.y, height: self.height, show_left_pane: self.left_pane_hidden })
    }

    pub fn advance(&mut self, dt: f32) -> bool {
        self.clock += dt as f64;
        if self.clock < self.next_update {
            return false;
        }
        self.next_update = self.clock + UPDATE_INTERVAL;
        true
    }

    fn changed(&self, current: &Geometry) -> bool {
        self.left_pane_hidden != current.left_pane || self.x != current.x || self.y != current.y || self.height != current.height
    }

    pub fn due(&mut self, current: Geometry) -> Option<NavigatorWindowPreferences> {
        if !self.changed(&current) || self.clock - self.last_save <= SAVE_INTERVAL {
            return None;
        }
        self.x = current.x;
        self.y = current.y;
        self.width = current.width;
        self.height = current.height;
        self.left_pane_hidden = current.left_pane;
        self.last_save = self.clock;
        Some(NavigatorWindowPreferences {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
            left_pane_hidden: self.left_pane_hidden,
            results_mode: RESULTS_MODE_ROWS,
        })
    }
}

pub fn keep_inside(x: i32, y: i32, width: i32, height: i32, screen: (i32, i32)) -> (i32, i32) {
    (x.max(0).min(screen.0 - width), y.max(0).min(screen.1 - height))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Geometry = Geometry { x: 100, y: 50, width: 425, height: 535, left_pane: false };

    #[test]
    fn fresh_windows_remember_their_placement_and_save_moves_after_five_seconds() {
        let mut prefs = WindowPrefs::default();
        assert_eq!(prefs.created(AT), None);
        assert!(prefs.advance(0.5));
        assert_eq!(prefs.due(AT), None);
        let moved = Geometry { x: 140, ..AT };
        assert_eq!(prefs.due(moved), None);
        for _ in 0..6 {
            prefs.advance(1.0);
        }
        let sent = prefs.due(moved).unwrap();
        assert_eq!((sent.x, sent.y, sent.width, sent.height, sent.left_pane_hidden, sent.results_mode), (140, 50, 425, 535, false, 0));
        assert_eq!(prefs.due(moved), None);
    }

    #[test]
    fn stored_preferences_restore_the_window_and_the_pane_flag() {
        let mut prefs = WindowPrefs::default();
        let stored = NavigatorWindowPreferences { x: 10, y: 20, width: 578, height: 600, left_pane_hidden: true, results_mode: 0 };
        prefs.store(&stored);
        assert_eq!(prefs.created(AT), Some(Restore { x: 10, y: 20, height: 600, show_left_pane: true }));
        assert!(prefs.advance(0.1));
        assert!(!prefs.advance(0.5));
        assert!(prefs.advance(0.5));
    }

    #[test]
    fn windows_stay_inside_the_screen() {
        assert_eq!(keep_inside(-5, 700, 400, 500, (1100, 720)), (0, 220));
        assert_eq!(keep_inside(900, 10, 400, 500, (1100, 720)), (700, 10));
    }
}
