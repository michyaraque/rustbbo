#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Countdown {
    started: f64,
    seconds: i32,
    shown: i32,
}

impl Countdown {
    pub fn new(seconds: i32, now: f64) -> Self {
        Self { started: now, seconds, shown: seconds.max(0) }
    }

    pub fn seconds_left(&self) -> i32 {
        self.shown
    }

    pub fn is_running(&self) -> bool {
        self.shown > 0
    }

    pub fn tick(&mut self, now: f64) -> bool {
        let left = (self.seconds - (now - self.started) as i32).max(0);
        let changed = left != self.shown;
        self.shown = left;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_countdown_changes_once_per_second_and_stops_at_zero() {
        let mut countdown = Countdown::new(2, 10.0);
        assert!(!countdown.tick(10.9));
        assert!(countdown.tick(11.0));
        assert_eq!(countdown.seconds_left(), 1);
        assert!(countdown.tick(20.0));
        assert!(!countdown.is_running());
        assert!(!countdown.tick(21.0));
    }
}
