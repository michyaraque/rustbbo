const TYPING_DELAY_MS: f64 = 1000.0;
const IDLE_DELAY_MS: f64 = 10000.0;
const MIN_PASTE_INTERVAL_MS: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PasteGuard {
    last_paste: f64,
}

impl PasteGuard {
    pub fn accepts(&mut self, previous_len: usize, len: usize, now: f64) -> bool {
        if len <= previous_len + 1 {
            return true;
        }
        let allowed = now - self.last_paste > MIN_PASTE_INTERVAL_MS;
        if allowed {
            self.last_paste = now;
        }
        allowed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draft {
    Empty,
    Spoken,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Typing,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct OneShot {
    fires_at: Option<f64>,
}

impl OneShot {
    fn start(&mut self, delay: f64, now: f64) {
        if self.fires_at.is_none() {
            self.fires_at = Some(now + delay);
        }
    }

    fn reset(&mut self) {
        self.fires_at = None;
    }

    fn complete(&mut self, now: f64) -> bool {
        let done = self.fires_at.is_some_and(|at| now >= at);
        if done {
            self.fires_at = None;
        }
        done
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TypingStatus {
    typing: bool,
    sent: bool,
    typing_timer: OneShot,
    idle_timer: OneShot,
}

impl TypingStatus {
    pub fn input_changed(&mut self, draft: Draft, now: f64) -> Option<Status> {
        self.idle_timer.reset();
        match draft {
            Draft::Empty => {
                self.typing = false;
                self.typing_timer.start(TYPING_DELAY_MS, now);
            }
            Draft::Private => return self.silence(),
            Draft::Spoken => {
                if !self.typing {
                    self.typing = true;
                    self.typing_timer.reset();
                    self.typing_timer.start(TYPING_DELAY_MS, now);
                }
                self.idle_timer.start(IDLE_DELAY_MS, now);
            }
        }
        None
    }

    pub fn silence(&mut self) -> Option<Status> {
        self.typing_timer.reset();
        self.idle_timer.reset();
        self.typing = false;
        let out = self.sent.then_some(Status::Stopped);
        self.sent = false;
        out
    }

    pub fn tick(&mut self, now: f64) -> Option<Status> {
        let mut out = None;
        if self.typing_timer.complete(now) {
            if self.typing {
                self.sent = true;
            }
            out = Some(self.status());
        }
        if self.idle_timer.complete(now) {
            if self.typing {
                self.sent = false;
            }
            self.typing = false;
            out = Some(self.status());
        }
        out
    }

    pub fn release(&mut self) {
        *self = Self::default();
    }

    fn status(&self) -> Status {
        if self.typing { Status::Typing } else { Status::Stopped }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pasting_is_noted_and_only_refused_twice_in_the_same_millisecond() {
        let mut guard = PasteGuard::default();
        assert!(guard.accepts(3, 4, 10.0));
        assert!(guard.accepts(0, 12, 20.0));
        assert!(!guard.accepts(0, 12, 20.0));
        assert!(guard.accepts(0, 12, 20.5));
    }

    use super::*;

    #[test]
    fn starts_a_second_after_the_first_key_and_cancels_when_sent() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        t.input_changed(Draft::Spoken, 500.0);
        assert_eq!(t.tick(999.0), None);
        assert_eq!(t.tick(1000.0), Some(Status::Typing));
        assert_eq!(t.silence(), Some(Status::Stopped));
        assert_eq!(t.tick(20000.0), None);
    }

    #[test]
    fn a_message_sent_before_the_delay_sends_nothing() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        assert_eq!(t.silence(), None);
        assert_eq!(t.tick(5000.0), None);
    }

    #[test]
    fn clearing_the_field_cancels_after_the_delay() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        assert_eq!(t.tick(1000.0), Some(Status::Typing));
        t.input_changed(Draft::Empty, 2000.0);
        assert_eq!(t.tick(3000.0), Some(Status::Stopped));
    }

    #[test]
    fn idling_ten_seconds_cancels() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        assert_eq!(t.tick(1000.0), Some(Status::Typing));
        assert_eq!(t.tick(9999.0), None);
        assert_eq!(t.tick(10000.0), Some(Status::Stopped));
        assert_eq!(t.silence(), None);
    }

    #[test]
    fn a_private_draft_never_tells_the_room() {
        let mut t = TypingStatus::default();
        assert_eq!(t.input_changed(Draft::Private, 0.0), None);
        assert_eq!(t.tick(20000.0), None);
    }

    #[test]
    fn a_draft_that_turns_private_stops_at_once_and_starts_again_when_spoken() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        assert_eq!(t.tick(1000.0), Some(Status::Typing));
        assert_eq!(t.input_changed(Draft::Private, 1500.0), Some(Status::Stopped));
        assert_eq!(t.input_changed(Draft::Private, 1600.0), None);
        assert_eq!(t.input_changed(Draft::Spoken, 2000.0), None);
        assert_eq!(t.tick(2999.0), None);
        assert_eq!(t.tick(3000.0), Some(Status::Typing));
    }

    #[test]
    fn a_draft_that_turns_private_before_the_delay_sends_nothing() {
        let mut t = TypingStatus::default();
        t.input_changed(Draft::Spoken, 0.0);
        assert_eq!(t.input_changed(Draft::Private, 500.0), None);
        assert_eq!(t.tick(20000.0), None);
    }
}
