use avatar::compose::{Expression, Gesture};

const GESTURE_MS: f64 = 3000.0;
const SIGN_MS: f64 = 5000.0;
const NUMBER_MS: f64 = 3000.0;
const WORD_MS: f64 = 1000.0;
const WORD_CHARACTERS: usize = 10;
const NO_SIGN: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GuideStatus {
    #[default]
    None,
    Guide,
    Requester,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Jitter(u64);

impl Jitter {
    fn new(seed: i32) -> Self {
        Self(0x9E37_79B9_7F4A_7C15 ^ (seed as u32 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) | 1)
    }

    fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitActions {
    pub expression: i32,
    expression_end: f64,
    pub gesture: i32,
    gesture_end: f64,
    pub sign: i32,
    sign_end: f64,
    pub sleeping: bool,
    pub talking: bool,
    talk_end: f64,
    pause_start: f64,
    pause_end: f64,
    pub blinking: bool,
    next_blink: f64,
    blink_end: f64,
    pub typing: bool,
    pub number: i32,
    number_end: f64,
    jitter: Jitter,
}

pub fn words(text: &str) -> i32 {
    text.encode_utf16().count().div_ceil(WORD_CHARACTERS) as i32
}

impl UnitActions {
    pub fn new(seed: i32, now: f64) -> Self {
        let mut jitter = Jitter::new(seed);
        let next_blink = now + blink_interval(&mut jitter);
        Self {
            expression: 0,
            expression_end: 0.0,
            gesture: 0,
            gesture_end: 0.0,
            sign: NO_SIGN,
            sign_end: 0.0,
            sleeping: false,
            talking: false,
            talk_end: 0.0,
            pause_start: 0.0,
            pause_end: 0.0,
            blinking: false,
            next_blink,
            blink_end: 0.0,
            typing: false,
            number: 0,
            number_end: 0.0,
            jitter,
        }
    }

    pub fn set_expression(&mut self, kind: i32, now: f64) {
        self.expression = kind;
        self.expression_end = now + Expression::duration_ms(kind) as f64;
    }

    pub fn set_gesture(&mut self, gesture: i32, now: f64) {
        self.gesture = gesture;
        self.gesture_end = now + GESTURE_MS;
    }

    pub fn set_sign(&mut self, sign: i32, now: f64) {
        self.sign = sign;
        self.sign_end = now + SIGN_MS;
    }

    pub fn set_number(&mut self, value: i32, now: f64) {
        self.number = value;
        self.number_end = now + NUMBER_MS;
    }

    pub fn talk(&mut self, words: i32, now: f64) {
        self.talking = true;
        self.talk_end = now + words as f64 * WORD_MS;
    }

    pub fn expression(&self) -> Option<Expression> {
        (self.expression > 0).then(|| Expression::from_id(self.expression)).flatten()
    }

    pub fn gesture(&self) -> Option<Gesture> {
        (self.gesture > 0).then(|| Gesture::from_id(self.gesture)).flatten()
    }

    pub fn sign(&self) -> Option<u32> {
        (self.sign > NO_SIGN).then_some(self.sign as u32)
    }

    pub fn eyes_closed(&self) -> bool {
        self.sleeping || self.blinking
    }

    pub fn tick(&mut self, now: f64) {
        self.tick_talk(now);
        if self.expression_end > 0.0 && now > self.expression_end {
            self.expression = 0;
            self.expression_end = 0.0;
        }
        if self.gesture_end > 0.0 && now > self.gesture_end {
            self.gesture = 0;
            self.gesture_end = 0.0;
        }
        if self.sign_end > 0.0 && now > self.sign_end {
            self.sign = NO_SIGN;
            self.sign_end = 0.0;
        }
        if now > self.next_blink {
            self.blinking = true;
            self.next_blink = now + blink_interval(&mut self.jitter);
            self.blink_end = now + 50.0 + self.jitter.next() * 200.0;
        }
        if self.blink_end > 0.0 && now > self.blink_end {
            self.blinking = false;
            self.blink_end = 0.0;
        }
        if self.number_end > 0.0 && now > self.number_end {
            self.number = 0;
            self.number_end = 0.0;
        }
    }

    fn tick_talk(&mut self, now: f64) {
        if self.talk_end <= 0.0 {
            return;
        }
        if now > self.talk_end {
            self.talking = false;
            self.talk_end = 0.0;
            self.pause_start = 0.0;
            self.pause_end = 0.0;
        } else if self.pause_end == 0.0 && self.pause_start == 0.0 {
            self.pause_start = now + 100.0 + self.jitter.next() * 200.0;
            self.pause_end = self.pause_start + 75.0 + self.jitter.next() * 75.0;
        } else if self.pause_start > 0.0 && now > self.pause_start {
            self.talking = false;
            self.pause_start = 0.0;
        } else if self.pause_end > 0.0 && now > self.pause_end {
            self.talking = true;
            self.pause_end = 0.0;
        }
    }
}

fn blink_interval(jitter: &mut Jitter) -> f64 {
    4500.0 + jitter.next() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_last_their_reference_time() {
        let mut a = UnitActions::new(1, 0.0);
        a.set_expression(2, 100.0);
        a.tick(1500.0);
        assert_eq!(a.expression(), Some(Expression::Blow));
        a.tick(1501.0);
        assert_eq!(a.expression(), None);
        a.set_expression(5, 2000.0);
        a.tick(2000.0);
        assert_eq!(a.expression(), Some(Expression::Idle));
        a.tick(2001.0);
        assert_eq!(a.expression, 0);
    }

    #[test]
    fn signs_and_numbers_expire() {
        let mut a = UnitActions::new(1, 0.0);
        a.set_sign(0, 0.0);
        a.set_number(3, 0.0);
        assert_eq!(a.sign(), Some(0));
        a.tick(3001.0);
        assert_eq!((a.sign(), a.number), (Some(0), 0));
        a.tick(5001.0);
        assert_eq!(a.sign(), None);
    }

    #[test]
    fn talking_pauses_and_stops_after_its_words() {
        let mut a = UnitActions::new(3, 0.0);
        assert_eq!(words("hello there, how are you"), 3);
        a.talk(1, 0.0);
        a.tick(1.0);
        assert!(a.talking);
        a.tick(301.0);
        assert!(!a.talking);
        a.tick(1001.0);
        assert!(!a.talking);
        assert_eq!((a.pause_start, a.pause_end), (0.0, 0.0));
    }

    #[test]
    fn blinks_between_four_and_a_half_and_five_and_a_half_seconds() {
        let mut a = UnitActions::new(7, 0.0);
        a.tick(4499.0);
        assert!(!a.blinking);
        a.tick(5501.0);
        assert!(a.blinking);
        a.tick(5752.0);
        assert!(!a.blinking);
    }
}
