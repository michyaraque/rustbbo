use assets::gamedata::Variables;

const DELAY: &str = "nux.noob.chat.reminder.delay";
const DEFAULT_DELAY: f64 = 240.0;
const MILLISECONDS: f64 = 1000.0;
const NUDGE_MS: f64 = 500.0;
const NUDGES: i32 = 10;
const NUDGE_HEIGHT: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Phase {
    #[default]
    Idle,
    Waiting {
        until: f64,
    },
    Nudging {
        since: f64,
    },
    Told,
}

#[derive(Debug, Default)]
pub struct ChatReminder {
    phase: Phase,
    shown: bool,
}

impl ChatReminder {
    pub fn newcomer_entered(&mut self, variables: &Variables, now_ms: f64) {
        if !self.shown {
            let delay = variables.get(DELAY).and_then(|delay| delay.trim().parse().ok()).unwrap_or(DEFAULT_DELAY);
            self.phase = Phase::Waiting { until: now_ms + delay * MILLISECONDS };
        }
    }

    pub fn left_room(&mut self) {
        self.phase = Phase::Idle;
    }

    pub fn typed(&mut self) {
        if matches!(self.phase, Phase::Waiting { .. }) {
            self.phase = Phase::Idle;
        }
    }

    pub fn focused(&mut self) {
        match self.phase {
            Phase::Nudging { .. } => {
                self.shown = true;
                self.phase = Phase::Idle;
            }
            Phase::Told => self.phase = Phase::Idle,
            Phase::Idle | Phase::Waiting { .. } => {}
        }
    }

    pub fn tick(&mut self, now_ms: f64) {
        match self.phase {
            Phase::Waiting { until } if now_ms >= until => self.phase = Phase::Nudging { since: now_ms },
            Phase::Nudging { since } if nudges(since, now_ms) >= NUDGES => {
                self.shown = true;
                self.phase = Phase::Told;
            }
            _ => {}
        }
    }

    pub fn is_nudging(&self) -> bool {
        matches!(self.phase, Phase::Nudging { .. })
    }

    pub fn is_told(&self) -> bool {
        self.is_nudging() || self.phase == Phase::Told
    }

    pub fn lift(&self, now_ms: f64) -> i32 {
        match self.phase {
            Phase::Nudging { since } if nudges(since, now_ms) % 2 != 0 => NUDGE_HEIGHT,
            _ => 0,
        }
    }
}

fn nudges(since: f64, now_ms: f64) -> i32 {
    ((now_ms - since) / NUDGE_MS) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting() -> ChatReminder {
        let mut reminder = ChatReminder::default();
        reminder.newcomer_entered(&Variables::parse("nux.noob.chat.reminder.delay=2"), 0.0);
        reminder
    }

    #[test]
    fn a_silent_newcomer_is_told_once_where_to_type() {
        let mut reminder = waiting();
        reminder.tick(1_999.0);
        assert!(!reminder.is_told());
        reminder.tick(2_000.0);
        assert!(reminder.is_nudging());
        assert_eq!([2_100.0, 2_600.0, 3_100.0].map(|now| reminder.lift(now)), [0, 1, 0]);
        reminder.tick(7_000.0);
        assert!(reminder.is_told() && !reminder.is_nudging());
        reminder.focused();
        reminder.newcomer_entered(&Variables::default(), 8_000.0);
        reminder.tick(f64::MAX);
        assert!(!reminder.is_told());
    }

    #[test]
    fn typing_first_or_leaving_the_room_cancels_it() {
        for cancel in [ChatReminder::typed, ChatReminder::left_room] {
            let mut reminder = waiting();
            cancel(&mut reminder);
            reminder.tick(60_000.0);
            assert!(!reminder.is_told());
        }
    }
}
