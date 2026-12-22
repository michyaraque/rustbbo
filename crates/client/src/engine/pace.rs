use platform::clock::{Duration, Instant};

use super::options::{BackgroundRate, Display};

const VSYNC_LEAD: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    pub presented: Duration,
    pub idle: Duration,
}

impl Pace {
    pub fn new(monitor: Duration, display: &Display, background: BackgroundRate) -> Self {
        let wanted = background.interval(display.frame_limit.interval(monitor));
        let presented = if display.vsync && wanted <= monitor { monitor - monitor / VSYNC_LEAD } else { wanted };
        Self { presented, idle: wanted.max(monitor) }
    }

    pub fn next(self, due: Instant, now: Instant) -> Instant {
        let steady = due + self.presented;
        if steady > now { steady } else { now + self.presented }
    }
}

#[cfg(test)]
mod tests {
    use super::super::options::FrameLimit;
    use super::*;

    #[test]
    fn a_late_frame_keeps_the_beat_and_a_lost_one_restarts_it() {
        let (start, millis) = (Instant::now(), Duration::from_millis);
        let pace = Pace { presented: millis(10), idle: millis(10) };
        assert_eq!(pace.next(start, start + millis(1)), start + millis(10));
        assert_eq!(pace.next(start, start + millis(25)), start + millis(35));
    }

    #[test]
    fn frames_wait_for_the_monitor_only_with_vsync() {
        let (monitor, unchanged) = (Duration::from_millis(8), BackgroundRate::Unchanged);
        let pace = |vsync, frame_limit, background| Pace::new(monitor, &Display { vsync, frame_limit, ..Display::default() }, background);
        let millis = Duration::from_millis;
        assert_eq!(pace(true, FrameLimit::Monitor, unchanged), Pace { presented: millis(7), idle: monitor });
        assert_eq!(pace(false, FrameLimit::Monitor, unchanged), Pace { presented: monitor, idle: monitor });
        assert_eq!(pace(true, FrameLimit::Unlimited, unchanged).presented, millis(7));
        assert_eq!(pace(false, FrameLimit::Unlimited, unchanged), Pace { presented: Duration::ZERO, idle: monitor });
        assert_eq!(pace(true, FrameLimit::Fps(50), unchanged), Pace { presented: millis(20), idle: millis(20) });
        assert_eq!(pace(true, FrameLimit::Monitor, BackgroundRate::Fps(5)), Pace { presented: millis(200), idle: millis(200) });
    }
}
