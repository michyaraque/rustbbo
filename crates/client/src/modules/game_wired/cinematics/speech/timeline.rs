use proto::messages::{CinematicSpeech, SpeechResult};

const FADE_MS: f64 = 160.0;
const LETTER_MS: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Shown,
    TimedOut,
    Gone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    elapsed_ms: f64,
    pub opacity: f64,
    closing: bool,
    reported: bool,
    pub can_advance: bool,
}

impl Timeline {
    pub fn new() -> Self {
        Self { elapsed_ms: 0.0, opacity: 0.0, closing: false, reported: false, can_advance: false }
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn close(&mut self) {
        self.closing = true;
        self.can_advance = false;
    }

    pub fn report(&mut self, result: SpeechResult) -> Option<SpeechResult> {
        (!std::mem::replace(&mut self.reported, true)).then_some(result)
    }

    pub fn advance(&mut self, dt_ms: f64, order: &CinematicSpeech, letters: usize) -> Step {
        if self.closing {
            self.opacity = (self.opacity - dt_ms / FADE_MS).max(0.0);
            return if self.opacity == 0.0 { Step::Gone } else { Step::Shown };
        }
        self.opacity = (self.opacity + dt_ms / FADE_MS).min(1.0);
        self.elapsed_ms += dt_ms;
        let written = FADE_MS + if order.reveal { letters as f64 * LETTER_MS } else { 0.0 };
        if order.timeout_ms > 0 && self.elapsed_ms >= written + f64::from(order.timeout_ms) {
            self.close();
            return Step::TimedOut;
        }
        self.can_advance = order.next_delay_ms.is_some_and(|delay| self.elapsed_ms >= written + f64::from(delay));
        Step::Shown
    }

    pub fn revealed(&self, order: &CinematicSpeech, letters: usize) -> usize {
        if order.reveal { letters.min(((self.elapsed_ms - FADE_MS).max(0.0) / LETTER_MS) as usize) } else { letters }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{RoomObjectCategory, RoomObjectRef};

    use super::*;

    fn order(timeout_ms: i32, next_delay_ms: Option<i32>) -> CinematicSpeech {
        CinematicSpeech {
            speaker: RoomObjectRef { category: RoomObjectCategory::User, id: 1 },
            timeout_ms,
            reveal: true,
            next_delay_ms,
            message_id: 1,
            speaker_on_right: false,
            text: String::new(),
        }
    }

    #[test]
    fn letters_appear_one_by_one_before_the_speech_can_advance() {
        let (mut line, order) = (Timeline::new(), order(0, Some(100)));
        assert_eq!((line.advance(160.0, &order, 10), line.opacity, line.revealed(&order, 10)), (Step::Shown, 1.0, 0));
        line.advance(95.0, &order, 10);
        assert_eq!((line.revealed(&order, 10), line.can_advance), (3, false));
        line.advance(305.0, &order, 10);
        assert_eq!((line.revealed(&order, 10), line.can_advance), (10, true));
    }

    #[test]
    fn a_timeout_closes_the_speech_and_reports_once() {
        let (mut line, order) = (Timeline::new(), order(500, None));
        assert_eq!(line.advance(660.0, &order, 0), Step::TimedOut);
        assert_eq!(line.report(SpeechResult::Timeout), Some(SpeechResult::Timeout));
        assert_eq!(line.report(SpeechResult::Cancel), None);
        assert_eq!(line.advance(80.0, &order, 0), Step::Shown);
        assert_eq!(line.advance(80.0, &order, 0), Step::Gone);
    }
}
