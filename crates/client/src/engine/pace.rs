use platform::clock::{Duration, Instant};
use platform::standing::{Speed, Standing, Urgency};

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
        beat(self.presented, due, now)
    }

    pub fn rest(self, due: Instant, now: Instant) -> Instant {
        beat(self.idle, due, now)
    }

    pub fn standing(self, background: BackgroundRate) -> Standing {
        Standing {
            urgency: if self.presented.is_zero() { Urgency::Usual } else { Urgency::Raised },
            speed: if background == BackgroundRate::Unchanged { Speed::Full } else { Speed::SystemDecides },
        }
    }
}

pub fn beat(step: Duration, due: Instant, now: Instant) -> Instant {
    let steady = due + step;
    if steady > now { steady } else { now + step }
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
    fn late_awakenings_do_not_add_up() {
        let (start, millis) = (Instant::now(), Duration::from_millis);
        let pace = Pace { presented: millis(33), idle: millis(33) };
        for wait in [Pace::next, Pace::rest] {
            let due = (0..30).fold(start, |due, turn| wait(pace, due, due + millis(turn % 5)));
            assert_eq!(due, start + millis(30 * 33));
        }
    }

    #[test]
    fn a_client_that_never_rests_gives_way_and_a_saving_one_lets_the_system_slow_it() {
        let (display, monitor) = (Display { vsync: false, ..Display::default() }, Duration::from_millis(8));
        let standing = |frame_limit, background| Pace::new(monitor, &Display { frame_limit, ..display }, background).standing(background);
        let (raised, usual) = (Urgency::Raised, Urgency::Usual);
        assert_eq!(standing(FrameLimit::Monitor, BackgroundRate::Unchanged), Standing { urgency: raised, speed: Speed::Full });
        assert_eq!(standing(FrameLimit::Monitor, BackgroundRate::Fps(30)), Standing { urgency: raised, speed: Speed::SystemDecides });
        assert_eq!(standing(FrameLimit::Unlimited, BackgroundRate::Unchanged), Standing { urgency: usual, speed: Speed::Full });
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
        assert_eq!(pace(true, FrameLimit::Fps(50), unchanged.at_most(100)).presented, millis(20));
        assert_eq!(pace(true, FrameLimit::Fps(50), BackgroundRate::Fps(25).at_most(20)).presented, millis(50));
    }
}
