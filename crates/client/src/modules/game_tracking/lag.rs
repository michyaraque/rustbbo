pub const ENABLED: &str = "lagWarningLog.enabled";
pub const INTERVAL: &str = "lagWarningLog.interval.seconds";
pub const DEFAULT_INTERVAL: i32 = 10;

#[derive(Debug, Default)]
pub struct LagWarnings {
    interval_ms: i64,
    last_ms: i64,
    count: i32,
}

impl LagWarnings {
    pub fn init(&mut self, enabled: bool, interval_seconds: i32) {
        self.interval_ms = if enabled { i64::from(interval_seconds) * 1000 } else { 0 };
    }

    pub fn warn(&mut self) {
        if self.interval_ms > 0 {
            self.count += 1;
        }
    }

    pub fn due(&mut self, now_ms: i64) -> Option<i32> {
        if self.count == 0 || (self.last_ms != 0 && now_ms - self.last_ms <= self.interval_ms) {
            return None;
        }
        self.last_ms = now_ms;
        Some(std::mem::take(&mut self.count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_are_gathered_between_reports() {
        let mut lag = LagWarnings::default();
        lag.warn();
        assert_eq!(lag.due(1), None);
        lag.init(true, 10);
        lag.warn();
        assert_eq!(lag.due(5000), Some(1));
        lag.warn();
        lag.warn();
        assert_eq!(lag.due(15_000), None);
        assert_eq!(lag.due(15_001), Some(2));
        assert_eq!(lag.due(90_000), None);
    }
}
