use platform::clock::{Duration, Instant};
use plugins::limits::REDRAW;

const WINDOW: Duration = Duration::from_secs(2);
const MOST_EFFORT: Duration = Duration::from_millis(900);
const CALM: Duration = Duration::from_millis(300);
const LONGEST_COUNTED: Duration = Duration::from_millis(400);
const MOST_BRAKES: u32 = 3;

pub struct Effort {
    since: Instant,
    taken: Duration,
    is_heavy: bool,
    brakes: u32,
    is_news: bool,
    drawn: f64,
    rests: bool,
}

impl Default for Effort {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            taken: Duration::ZERO,
            is_heavy: false,
            brakes: 0,
            is_news: false,
            drawn: f64::NEG_INFINITY,
            rests: false,
        }
    }
}

impl Effort {
    fn follow_time(&mut self) {
        if self.since.elapsed() >= WINDOW {
            self.end_window();
        }
    }

    fn end_window(&mut self) {
        if !self.is_heavy && self.taken < CALM {
            self.brakes = self.brakes.saturating_sub(1);
        }
        (self.since, self.taken, self.is_heavy) = (Instant::now(), Duration::ZERO, false);
    }

    pub fn add(&mut self, took: Duration) {
        self.follow_time();
        self.taken += took.min(LONGEST_COUNTED);
        if self.taken > MOST_EFFORT {
            self.brake();
        }
    }

    pub fn brake(&mut self) {
        if !std::mem::replace(&mut self.is_heavy, true) {
            self.is_news |= self.brakes == 0;
            self.brakes = (self.brakes + 1).min(MOST_BRAKES);
        }
    }

    pub fn has_begun_to_brake(&mut self) -> bool {
        std::mem::take(&mut self.is_news)
    }

    pub fn shortened(&self, usual: Duration) -> Duration {
        usual / (1 << self.brakes)
    }

    pub fn begin_drawing(&mut self, now: f64) {
        self.follow_time();
        self.rests = self.brakes > 0 && now - self.drawn < REDRAW.as_secs_f64() * f64::from(1 << self.brakes);
        if !self.rests {
            self.drawn = now;
        }
    }

    pub fn rests(&self) -> bool {
        self.rests
    }

    pub fn lately(&self) -> Duration {
        if self.since.elapsed() < WINDOW { self.taken } else { Duration::ZERO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawings(effort: &mut Effort) -> usize {
        effort.drawn = f64::NEG_INFINITY;
        let moments = (0..32).map(|quarter| f64::from(quarter) * REDRAW.as_secs_f64());
        moments
            .filter(|&now| {
                effort.begin_drawing(now);
                !effort.rests()
            })
            .count()
    }

    #[test]
    fn a_heavy_one_is_drawn_less_and_less_until_it_calms_down() {
        let mut effort = Effort::default();
        let mut drawn = vec![drawings(&mut effort)];
        for _ in 0..4 {
            (0..4).for_each(|_| effort.add(Duration::from_millis(300)));
            drawn.push(drawings(&mut effort));
            effort.end_window();
        }
        assert_eq!(drawn, [32, 16, 8, 4, 4]);
        (0..3).for_each(|_| effort.end_window());
        assert_eq!(drawings(&mut effort), 32);
    }

    #[test]
    fn one_pause_of_the_computer_slows_nobody_down() {
        let mut effort = Effort::default();
        effort.add(Duration::from_secs(5));
        assert!(!effort.has_begun_to_brake() && effort.shortened(WINDOW) == WINDOW);
    }

    #[test]
    fn it_is_told_once_and_has_less_time_for_what_cannot_wait() {
        let mut effort = Effort::default();
        (0..9).for_each(|_| effort.add(Duration::from_millis(300)));
        assert!(effort.has_begun_to_brake() && !effort.has_begun_to_brake());
        assert_eq!(effort.shortened(WINDOW), WINDOW / 2);
    }
}
