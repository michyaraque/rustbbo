use ahash::AHashMap;

const MAX_TRACKED: usize = 1024;
const FORGET_AFTER: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    pub color: u32,
    pub alpha: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Placeholders {
    pub pulse: Option<Pulse>,
    pub delay: f64,
    pub fade: f64,
    since: AHashMap<u64, f64>,
}

impl Placeholders {
    pub fn due(&mut self, key: u64, now: f64) -> Option<Pulse> {
        let pulse = self.pulse?;
        if self.since.len() >= MAX_TRACKED && !self.since.contains_key(&key) {
            self.since.clear();
        }
        let first = *self.since.entry(key).or_insert(now);
        let shown = now - first - self.delay;
        if shown < 0.0 {
            return None;
        }
        let ramp = if self.fade > 0.0 { (shown / self.fade).min(1.0) } else { 1.0 };
        Some(Pulse { alpha: (pulse.alpha as f64 * ramp).round() as u8, ..pulse })
    }

    pub fn prune(&mut self, now: f64) {
        if !self.since.is_empty() {
            self.since.retain(|_, seen| now - *seen < FORGET_AFTER);
        }
    }

    pub fn tracked(&self) -> usize {
        self.since.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PULSE: Pulse = Pulse { color: 0x808080, alpha: 40 };

    #[test]
    fn shows_only_after_the_delay_and_only_when_enabled() {
        let mut p = Placeholders { pulse: Some(PULSE), delay: 0.15, ..Placeholders::default() };
        assert_eq!(p.due(1, 10.0), None);
        assert_eq!(p.due(1, 10.1), None);
        assert_eq!(p.due(1, 10.2), Some(PULSE));
        p.pulse = None;
        assert_eq!(p.due(1, 11.0), None);
    }

    #[test]
    fn fades_in_after_the_delay() {
        let mut p = Placeholders { pulse: Some(PULSE), delay: 0.15, fade: 0.2, ..Placeholders::default() };
        assert_eq!(p.due(7, 1.0), None);
        assert_eq!(p.due(7, 1.1), None);
        assert_eq!(p.due(7, 1.2).map(|q| q.alpha), Some(10));
        assert_eq!(p.due(7, 1.3).map(|q| q.alpha), Some(30));
        assert_eq!(p.due(7, 2.0).map(|q| q.alpha), Some(40));
    }

    #[test]
    fn stays_bounded_and_forgets_old_entries() {
        let mut p = Placeholders { pulse: Some(PULSE), delay: 0.0, ..Placeholders::default() };
        for key in 0..(MAX_TRACKED as u64 + 10) {
            p.due(key, 0.0);
        }
        assert!(p.tracked() <= MAX_TRACKED);
        p.prune(FORGET_AFTER + 1.0);
        assert_eq!(p.tracked(), 0);
    }
}
