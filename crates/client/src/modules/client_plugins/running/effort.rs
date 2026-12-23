use platform::clock::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(2);
const MOST_EFFORT: Duration = Duration::from_millis(900);

const LONGEST_COUNTED: Duration = Duration::from_millis(400);

pub struct Effort {
    since: Instant,
    taken: Duration,
}

impl Default for Effort {
    fn default() -> Self {
        Self { since: Instant::now(), taken: Duration::ZERO }
    }
}

impl Effort {
    pub fn add(&mut self, took: Duration) {
        if self.since.elapsed() >= WINDOW {
            *self = Self::default();
        }
        self.taken += took.min(LONGEST_COUNTED);
    }

    pub fn is_too_much(&self) -> bool {
        self.taken > MOST_EFFORT
    }

    pub fn lately(&self) -> Duration {
        if self.since.elapsed() < WINDOW { self.taken } else { Duration::ZERO }
    }
}
