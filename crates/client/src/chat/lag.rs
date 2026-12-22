use ahash::AHashMap;

const THRESHOLD_MS: f64 = 2500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Prompt,
    Late,
}

#[derive(Debug, Default)]
pub struct SentLines {
    at_ms: AHashMap<i32, f64>,
}

impl SentLines {
    pub fn sent(&mut self, tracking: i32, now_ms: f64) {
        self.at_ms.insert(tracking, now_ms);
    }

    pub fn received(&mut self, tracking: i32, now_ms: f64) -> Option<Echo> {
        let sent = self.at_ms.remove(&tracking)?;
        Some(if now_ms - sent > THRESHOLD_MS { Echo::Late } else { Echo::Prompt })
    }

    pub fn clear(&mut self) {
        self.at_ms.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_takes_long_to_come_back_is_late() {
        let mut lines = SentLines::default();
        lines.sent(0, 100.0);
        lines.sent(1, 100.0);
        assert_eq!(lines.received(0, 2600.0), Some(Echo::Prompt));
        assert_eq!(lines.received(1, 2601.0), Some(Echo::Late));
        assert_eq!(lines.received(1, 9000.0), None);
    }
}
