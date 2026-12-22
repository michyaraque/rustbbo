const TYPING_INTERVAL: f32 = 3.0;
const IDLE_INTERVAL: f32 = 5.0;

#[derive(Debug, Default)]
pub struct TypingWatch {
    elapsed: Option<f32>,
    length: usize,
    reported: bool,
}

impl TypingWatch {
    pub fn restart(&mut self, length: usize) {
        self.elapsed = Some(0.0);
        self.length = length;
    }

    pub fn stop(&mut self) {
        self.elapsed = None;
    }

    pub fn forget(&mut self) {
        self.reported = false;
    }

    pub fn tick(&mut self, dt: f32, length: usize) -> Option<bool> {
        let elapsed = self.elapsed.as_mut()?;
        *elapsed += dt;
        if *elapsed < TYPING_INTERVAL {
            return None;
        }
        *elapsed -= TYPING_INTERVAL;
        let typing = std::mem::replace(&mut self.length, length) != length;
        (std::mem::replace(&mut self.reported, typing) != typing).then_some(typing)
    }
}

#[derive(Debug, Default)]
pub struct IdleWatch {
    elapsed: f32,
    active_at: f64,
}

impl IdleWatch {
    pub fn touch(&mut self, now: f64) {
        self.active_at = now;
    }

    pub fn tick(&mut self, dt: f32, now: f64) -> Option<f64> {
        self.elapsed += dt;
        if self.elapsed < IDLE_INTERVAL {
            return None;
        }
        self.elapsed -= IDLE_INTERVAL;
        Some(now - self.active_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_is_reported_only_when_it_changes() {
        let mut watch = TypingWatch::default();
        assert_eq!(watch.tick(9.0, 4), None);
        watch.restart(0);
        assert_eq!(watch.tick(1.0, 4), None);
        assert_eq!(watch.tick(2.0, 4), Some(true));
        assert_eq!(watch.tick(3.0, 6), None);
        assert_eq!(watch.tick(3.0, 6), Some(false));
        assert_eq!(watch.tick(3.0, 6), None);
    }

    #[test]
    fn idleness_is_checked_every_five_seconds() {
        let mut watch = IdleWatch::default();
        watch.touch(100.0);
        assert_eq!(watch.tick(4.0, 500.0), None);
        assert_eq!(watch.tick(1.0, 500.0), Some(400.0));
        watch.touch(500.0);
        assert_eq!(watch.tick(5.0, 505.0), Some(5.0));
    }
}
