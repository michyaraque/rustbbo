const INTERVAL_MS: f64 = 30.0;

#[derive(Debug)]
pub struct Sending {
    dragging: bool,
    moved: bool,
    live: bool,
    last: bool,
    sent_at: f64,
}

impl Default for Sending {
    fn default() -> Self {
        Self { dragging: false, moved: false, live: false, last: false, sent_at: f64::NEG_INFINITY }
    }
}

impl Sending {
    pub fn begin(&mut self) {
        self.dragging = true;
        self.moved = false;
    }

    pub fn moved(&mut self) {
        self.moved = true;
        self.live = true;
    }

    pub fn end(&mut self) {
        self.dragging = false;
        self.last |= std::mem::take(&mut self.moved);
    }

    pub fn cancel(&mut self) {
        *self = Self { sent_at: self.sent_at, ..Self::default() };
    }

    pub fn sent(&mut self, now: f64) {
        self.sent_at = now;
    }

    pub fn is_idle(&self) -> bool {
        !self.dragging && !self.live && !self.last
    }

    pub fn take_due(&mut self, now: f64) -> bool {
        if !(self.live || self.last) || now - self.sent_at < INTERVAL_MS {
            return false;
        }
        self.sent_at = now;
        self.live = false;
        self.last &= self.dragging;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drags_send_at_most_once_per_interval_and_once_more_at_the_end() {
        let mut sending = Sending::default();
        sending.begin();
        assert!(!sending.take_due(0.0));
        sending.moved();
        assert!(sending.take_due(0.0));
        sending.moved();
        assert!(!sending.take_due(10.0));
        assert!(sending.take_due(30.0));
        sending.end();
        assert!(!sending.is_idle());
        assert!(sending.take_due(61.0));
        assert!(sending.is_idle() && !sending.take_due(100.0));
    }

    #[test]
    fn a_press_without_movement_or_a_cancelled_drag_sends_nothing() {
        let mut sending = Sending::default();
        sending.begin();
        sending.end();
        assert!(sending.is_idle());
        sending.begin();
        sending.moved();
        sending.cancel();
        assert!(sending.is_idle() && !sending.take_due(1000.0));
    }
}
