use platform::clock::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(2);
/// What a plugin can take of each window of time before it is paused.
const MOST_EFFORT: Duration = Duration::from_millis(900);

/// What counts of one message at most, for a computer that sleeps meanwhile.
const LONGEST_COUNTED: Duration = Duration::from_millis(400);

/// The time a plugin has taken lately, whatever it was for.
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

    /// Whether it is so much that the client goes slow.
    pub fn is_too_much(&self) -> bool {
        self.taken > MOST_EFFORT
    }

    pub fn lately(&self) -> Duration {
        if self.since.elapsed() < WINDOW { self.taken } else { Duration::ZERO }
    }
}
