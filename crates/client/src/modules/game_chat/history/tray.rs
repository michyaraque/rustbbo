const ANIMATION_DURATION_MS: f64 = 140.0;
const BUBBLE_WIDTH_NORMAL: i32 = 350;
pub const TIMESTAMP_FIXED_WIDTH: i32 = 62;
pub const OPENED_WIDTH: i32 = BUBBLE_WIDTH_NORMAL + TIMESTAMP_FIXED_WIDTH + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayChange {
    Opened { scroll_to_bottom: bool },
    Closing { most_recent: bool },
    Closed,
}

#[derive(Debug, Clone, Default)]
pub struct Tray {
    pub open: bool,
    pub width: i32,
    animation: Option<(i32, i32, f64)>,
    opened_in_room: bool,
    closed_in_most_recent: bool,
}

impl Tray {
    pub fn is_animating(&self) -> bool {
        self.animation.is_some()
    }

    pub fn toggle(&mut self, most_recent: bool, view_active: bool) -> Option<TrayChange> {
        if self.open { self.close(most_recent) } else { Some(self.start_opening(view_active)) }
    }

    pub fn close(&mut self, most_recent: bool) -> Option<TrayChange> {
        if !self.open {
            return None;
        }
        self.open = false;
        self.closed_in_most_recent = most_recent;
        self.animate_to(0);
        Some(TrayChange::Closing { most_recent })
    }

    fn start_opening(&mut self, view_active: bool) -> TrayChange {
        self.open = true;
        let scroll_to_bottom = !view_active && (!self.opened_in_room || self.closed_in_most_recent);
        if !view_active {
            self.opened_in_room = true;
        }
        self.animate_to(OPENED_WIDTH);
        TrayChange::Opened { scroll_to_bottom }
    }

    fn animate_to(&mut self, target: i32) {
        self.animation = (self.width != target).then_some((self.width, target, 0.0));
    }

    pub fn update(&mut self, dt_ms: f64) -> Option<TrayChange> {
        let (from, to, elapsed) = self.animation.as_mut()?;
        *elapsed += dt_ms;
        let t = (*elapsed / ANIMATION_DURATION_MS).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.width = (*from as f64 + (*to - *from) as f64 * eased).round() as i32;
        if t < 1.0 {
            return None;
        }
        self.width = *to;
        self.animation = None;
        (self.width == 0).then_some(TrayChange::Closed)
    }

    pub fn reset_room(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_animates_to_the_full_width_and_scrolls_once() {
        let mut t = Tray::default();
        assert_eq!(t.toggle(false, false), Some(TrayChange::Opened { scroll_to_bottom: true }));
        assert_eq!(t.update(70.0), None);
        assert_eq!(t.width, (OPENED_WIDTH as f64 * 0.875).round() as i32);
        t.update(100.0);
        assert_eq!(t.width, 413);
        assert_eq!(t.toggle(false, true), Some(TrayChange::Closing { most_recent: false }));
        assert_eq!(t.update(200.0), Some(TrayChange::Closed));
        assert_eq!(t.toggle(false, false), Some(TrayChange::Opened { scroll_to_bottom: false }));
        t.close(true);
        t.update(200.0);
        assert_eq!(t.toggle(false, false), Some(TrayChange::Opened { scroll_to_bottom: true }));
    }
}
