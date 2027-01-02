use std::cell::Cell;
use std::rc::Rc;

use platform::clock::Duration;

const MOST: Duration = Duration::from_millis(4);
const LEAST: Duration = Duration::from_millis(1);
const PART_OF_A_FRAME: f32 = 0.25;

#[derive(Debug, Clone)]
pub struct Budget(Rc<Cell<Duration>>);

impl Default for Budget {
    fn default() -> Self {
        Self(Rc::new(Cell::new(MOST)))
    }
}

impl Budget {
    pub fn refill(&self, frame: f32) {
        self.0.set(Duration::from_secs_f32(frame.clamp(0.0, 1.0) * PART_OF_A_FRAME).clamp(LEAST, MOST));
    }

    pub fn left(&self) -> Duration {
        self.0.get()
    }

    pub fn spend(&self, took: Duration) {
        self.0.set(self.left().saturating_sub(took));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_frame_gives_less_time_and_a_long_one_never_more_than_usual() {
        let budget = Budget::default();
        let given = |frame: f32| {
            budget.refill(frame);
            budget.left()
        };
        assert_eq!((given(1.0 / 30.0), given(0.5)), (MOST, MOST));
        assert!(given(1.0 / 144.0) < Duration::from_millis(2));
        assert_eq!(given(0.0), LEAST);
    }

    #[test]
    fn all_the_plugins_spend_the_same_one() {
        let (budget, other) = (Budget::default(), Budget::default());
        let shared = budget.clone();
        shared.spend(Duration::from_millis(3));
        assert_eq!((budget.left(), other.left()), (Duration::from_millis(1), MOST));
        shared.spend(Duration::from_millis(9));
        assert!(budget.left().is_zero());
    }
}
