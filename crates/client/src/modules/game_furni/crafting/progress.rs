const STEP_MS: f64 = 70.0;
const STEP: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    done: f64,
    due_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Advance {
    Waiting,
    Moved(f64),
    Finished,
}

impl Progress {
    pub fn start(now_ms: f64) -> Self {
        Self { done: 0.0, due_ms: now_ms + STEP_MS }
    }

    pub fn advance(&mut self, now_ms: f64) -> Advance {
        let mut moved = false;
        while self.due_ms <= now_ms {
            self.due_ms += STEP_MS;
            self.done += STEP;
            moved = true;
            if self.done >= 1.0 {
                return Advance::Finished;
            }
        }
        if moved { Advance::Moved(self.done) } else { Advance::Waiting }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_fills_in_steps() {
        let mut progress = Progress::start(0.0);
        assert_eq!(progress.advance(69.0), Advance::Waiting);
        assert_eq!(progress.advance(70.0), Advance::Moved(STEP));
        assert_eq!(progress.advance(210.0), Advance::Moved(STEP + STEP + STEP));
        let finished = (0..200).map(|i| 210.0 + f64::from(i) * STEP_MS).position(|now| progress.advance(now) == Advance::Finished);
        assert!(finished.is_some_and(|steps| (47..=48).contains(&steps)), "{finished:?}");
    }
}
