use ahash::AHashMap;

pub const INTERVAL: &str = "latencytest.interval";
pub const REPORT_INDEX: &str = "latencytest.report.index";
pub const REPORT_DELTA: &str = "latencytest.report.delta";
pub const DEFAULT_INTERVAL: i32 = 20_000;
pub const DEFAULT_REPORT_INDEX: i32 = 100;
pub const DEFAULT_REPORT_DELTA: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub average: i32,
    pub filtered_average: i32,
    pub count: i32,
}

#[derive(Debug, Default)]
pub struct LatencyTracker {
    enabled: bool,
    next_id: i32,
    interval: i32,
    report_index: usize,
    report_delta: i32,
    last_test: i64,
    last_reported: i32,
    latest: Option<u32>,
    values: Vec<i32>,
    sent: AHashMap<i32, i64>,
}

impl LatencyTracker {
    pub fn init(&mut self, interval: i32, report_index: i32, report_delta: i32) {
        self.interval = interval;
        self.report_index = report_index.max(0) as usize;
        self.report_delta = report_delta;
        self.enabled = interval >= 1;
        self.values.clear();
        self.sent.clear();
    }

    pub fn latest(&self) -> Option<u32> {
        self.latest
    }

    pub fn due(&self, now: i64) -> bool {
        self.enabled && now - self.last_test > self.interval as i64
    }

    pub fn ping(&mut self, now: i64) -> i32 {
        self.last_test = now;
        let id = self.next_id;
        self.sent.insert(id, now);
        self.next_id += 1;
        id
    }

    pub fn pong(&mut self, id: i32, now: i64) -> Option<Report> {
        let sent = self.sent.remove(&id)?;
        let latency = (now - sent) as i32;
        self.latest = Some(latency.max(0) as u32);
        self.values.push(latency);
        if self.report_index == 0 || self.values.len() != self.report_index {
            return None;
        }
        let count = self.values.len() as i32;
        let average = self.values.iter().sum::<i32>() / count;
        let kept: Vec<i32> = self.values.iter().copied().filter(|&v| v < average * 2).collect();
        self.values.clear();
        if kept.is_empty() {
            return None;
        }
        let filtered_average = kept.iter().sum::<i32>() / kept.len() as i32;
        if (average - self.last_reported).abs() > self.report_delta || self.last_reported == 0 {
            self.last_reported = average;
            return Some(Report { average, filtered_average, count });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pings_after_the_interval_and_measures_the_pong() {
        let mut t = LatencyTracker::default();
        t.init(20_000, 100, 3);
        assert!(!t.due(20_000));
        assert!(t.due(20_001));
        let id = t.ping(20_001);
        assert!(!t.due(30_000));
        assert_eq!(t.pong(id, 20_081), None);
        assert_eq!(t.latest(), Some(80));
        assert_eq!(t.pong(id, 20_090), None);
    }

    #[test]
    fn disabled_with_an_interval_below_one() {
        let mut t = LatencyTracker::default();
        t.init(0, 100, 3);
        assert!(!t.due(1_000_000));
    }

    #[test]
    fn reports_averages_once_the_index_is_reached() {
        let mut t = LatencyTracker::default();
        t.init(1, 3, 3);
        let mut report = None;
        for (i, latency) in [40, 50, 300].into_iter().enumerate() {
            let now = i as i64 * 10;
            let id = t.ping(now);
            report = t.pong(id, now + latency);
        }
        assert_eq!(report, Some(Report { average: 130, filtered_average: 45, count: 3 }));
    }
}
