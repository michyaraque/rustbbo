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
    pub reveal: f64,
    since: AHashMap<u64, f64>,
    arrived: AHashMap<u64, f64>,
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

    pub fn arrived(&mut self, key: u64, now: f64) -> Option<f32> {
        let start = match self.arrived.get(&key) {
            Some(&start) => start,
            None => {
                self.since.remove(&key)?;
                if self.reveal <= 0.0 {
                    return None;
                }
                if self.arrived.len() >= MAX_TRACKED {
                    self.arrived.clear();
                }
                self.arrived.insert(key, now);
                now
            }
        };
        let t = ((now - start) / self.reveal).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            self.arrived.remove(&key);
            return None;
        }
        Some(crate::animation::easing::ease_out_cubic(f64::from(t)) as f32)
    }

    pub fn prune(&mut self, now: f64) {
        if !self.since.is_empty() {
            self.since.retain(|_, seen| now - *seen < FORGET_AFTER);
        }
        if !self.arrived.is_empty() {
            self.arrived.retain(|_, start| now - *start < FORGET_AFTER);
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
    fn an_image_that_was_waiting_fades_in_once() {
        let mut p = Placeholders { pulse: Some(PULSE), delay: 0.15, reveal: 0.25, ..Placeholders::default() };
        assert_eq!(p.arrived(3, 1.0), None);
        p.due(3, 1.0);
        assert_eq!(p.arrived(3, 2.0), Some(0.0));
        let half = p.arrived(3, 2.125).unwrap();
        assert!(half > 0.5 && half < 1.0);
        assert_eq!(p.arrived(3, 2.25), None);
        assert_eq!(p.arrived(3, 2.3), None);
        p.reveal = 0.0;
        p.due(4, 3.0);
        assert_eq!(p.arrived(4, 3.1), None);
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
