use proto::messages::PerformanceLog;

pub const TOLD: &str = "client.tells.performance";
pub const SLOW_LIMIT: &str = "performancetest.slowupdatelimit";
pub const INTERVAL: &str = "performancetest.interval";
pub const REPORT_LIMIT: &str = "performancetest.reportlimit";
pub const DISTRIBUTION: &str = "performancetest.distribution.enabled";
pub const DEVIANCE: &str = "performancetest.distribution.deviancelimit.percent";
pub const DEFAULT_SLOW_LIMIT: i32 = 1000;
pub const DEFAULT_INTERVAL: i32 = 60;
pub const DEFAULT_REPORT_LIMIT: i32 = 10;
pub const DEFAULT_DEVIANCE: i32 = 10;

const UNKNOWN: &str = "unknown";
const FLASH_VERSION: &str = "WEB 0,0,0,0";
const MEMORY_KB: i32 = 256 * 1024;
const RESERVED: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reports {
    Always,
    WhenChangedBy { percent: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub slow_ms: i32,
    pub interval_seconds: i32,
    pub limit: i32,
    pub reports: Reports,
}

#[derive(Debug, Default)]
pub struct PerformanceTracker {
    rules: Option<Rules>,
    updates: i32,
    slow_updates: i32,
    average_ms: f64,
    reported_ms: f64,
    last_ms: i64,
    reports: i32,
}

fn percent_apart(a: f64, b: f64) -> f64 {
    if a == b { 0.0 } else { 100.0 * (1.0 - a.min(b) / a.max(b)) }
}

impl PerformanceTracker {
    pub fn init(&mut self, rules: Option<Rules>) {
        self.rules = rules;
    }

    pub fn update(&mut self, frame_ms: f64, now_ms: i64) -> Option<PerformanceLog> {
        let rules = self.rules?;
        let is_slow = frame_ms > f64::from(rules.slow_ms);
        if is_slow {
            self.slow_updates += 1;
        } else {
            self.updates += 1;
            self.average_ms += (frame_ms - self.average_ms) / f64::from(self.updates);
        }
        if now_ms - self.last_ms <= i64::from(rules.interval_seconds) * 1000 || self.reports >= rules.limit {
            return None;
        }
        self.last_ms = now_ms;
        let has_changed = match rules.reports {
            Reports::WhenChangedBy { percent } if self.reports > 0 => {
                percent_apart(self.reported_ms, self.average_ms) >= f64::from(percent)
            }
            _ => true,
        };
        (has_changed || is_slow).then(|| self.report(now_ms))
    }

    fn report(&mut self, now_ms: i64) -> PerformanceLog {
        self.reports += 1;
        self.reported_ms = self.average_ms;
        self.updates = 0;
        PerformanceLog {
            running_seconds: i32::try_from(now_ms / 1000).unwrap_or(i32::MAX),
            user_agent: UNKNOWN.into(),
            flash_version: FLASH_VERSION.into(),
            system: UNKNOWN.into(),
            browser: String::new(),
            is_debugger: false,
            memory_kb: MEMORY_KB,
            reserved: RESERVED,
            garbage_collections: 0,
            average_update_ms: std::mem::take(&mut self.average_ms) as i32,
            slow_updates: std::mem::take(&mut self.slow_updates),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules { slow_ms: 1000, interval_seconds: 60, limit: 2, reports: Reports::Always };

    fn tracker(rules: Option<Rules>) -> PerformanceTracker {
        let mut tracker = PerformanceTracker::default();
        tracker.init(rules);
        tracker
    }

    #[test]
    fn nothing_is_reported_unless_it_was_asked_for() {
        let mut quiet = tracker(None);
        assert_eq!(quiet.update(5000.0, 600_000), None);
        assert_eq!((quiet.updates, quiet.slow_updates), (0, 0));
    }

    #[test]
    fn each_report_has_its_own_average_and_there_is_a_last_one() {
        let mut busy = tracker(Some(RULES));
        assert_eq!((busy.update(10.0, 1000), busy.update(20.0, 2000), busy.update(3000.0, 60_000)), (None, None, None));
        let first = busy.update(30.0, 60_001).expect("a minute has passed");
        assert_eq!((first.average_update_ms, first.slow_updates, first.running_seconds), (20, 1, 60));
        assert_eq!(busy.update(8.0, 120_001), None, "not before another minute");
        let second = busy.update(8.0, 120_002).expect("another minute");
        assert_eq!((second.average_update_ms, second.slow_updates), (8, 0));
        assert_eq!(busy.update(8.0, 999_000), None);
    }

    #[test]
    fn an_average_like_the_last_one_is_not_repeated_when_only_changes_count() {
        let mut steady = tracker(Some(Rules { limit: 10, reports: Reports::WhenChangedBy { percent: 10 }, ..RULES }));
        assert!(steady.update(20.0, 60_001).is_some());
        assert_eq!(steady.update(19.0, 120_002), None);
        assert!(steady.update(40.0, 180_003).is_some());
    }
}
