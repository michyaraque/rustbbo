const TICK_MS: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct ReleaseTimer {
    repeat: i32,
    started_ms: f64,
}

impl ReleaseTimer {
    fn count(&self, now_ms: f64) -> i32 {
        ((now_ms - self.started_ms) / TICK_MS).floor().max(0.0) as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChatBlock {
    timer: Option<ReleaseTimer>,
    shown: i32,
}

impl ChatBlock {
    pub fn flood(&mut self, seconds: i32, now_ms: f64) {
        match self.timer.as_mut() {
            Some(timer) => timer.started_ms = now_ms,
            None => self.timer = Some(ReleaseTimer { repeat: seconds, started_ms: now_ms }),
        }
        self.shown = seconds;
    }

    pub fn tick(&mut self, now_ms: f64) {
        let Some(timer) = self.timer else { return };
        let count = timer.count(now_ms);
        if timer.repeat > 0 && count >= timer.repeat {
            self.timer = None;
        } else if count > 0 {
            self.shown = timer.repeat - count;
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn blocked(&self) -> bool {
        self.timer.is_some()
    }

    pub fn remaining(&self) -> Option<i32> {
        self.timer.map(|_| self.shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_each_second_and_releases_at_the_end() {
        let mut block = ChatBlock::default();
        block.flood(3, 0.0);
        assert_eq!(block.remaining(), Some(3));
        block.tick(999.0);
        assert_eq!(block.remaining(), Some(3));
        block.tick(1000.0);
        assert_eq!(block.remaining(), Some(2));
        block.tick(2500.0);
        assert_eq!(block.remaining(), Some(1));
        block.tick(3000.0);
        assert!(!block.blocked());
        assert_eq!(block.remaining(), None);
    }

    #[test]
    fn a_new_flood_restarts_the_running_timer_with_its_first_length() {
        let mut block = ChatBlock::default();
        block.flood(5, 0.0);
        block.tick(2000.0);
        block.flood(10, 2000.0);
        assert_eq!(block.remaining(), Some(10));
        block.tick(3000.0);
        assert_eq!(block.remaining(), Some(4));
        block.tick(7000.0);
        assert!(!block.blocked());
    }
}
