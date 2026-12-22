const TICK_MS: f64 = 80.0;
const HEIGHT: f64 = 10.0;
const AMPLITUDE: f64 = 40.0;
const TURNS: u32 = 7;
const LEAST_STEP: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wiggle {
    offset: f64,
    falling: bool,
    turns: u32,
    pending_ms: f64,
}

impl Default for Wiggle {
    fn default() -> Self {
        Self { offset: -HEIGHT, falling: true, turns: 0, pending_ms: 0.0 }
    }
}

impl Wiggle {
    pub fn offset(&self) -> i32 {
        self.offset as i32
    }

    pub fn is_over(&self) -> bool {
        self.turns >= TURNS
    }

    pub fn advance(&mut self, elapsed_ms: f64) -> bool {
        let before = self.offset();
        self.pending_ms += elapsed_ms;
        while self.pending_ms >= TICK_MS && !self.is_over() {
            self.pending_ms -= TICK_MS;
            self.tick();
        }
        self.offset() != before
    }

    fn tick(&mut self) {
        let height = HEIGHT * f64::from(TURNS - self.turns) / f64::from(TURNS);
        let step = ((self.offset.abs() / height).sin() * AMPLITUDE).max(LEAST_STEP);
        let limit = if self.falling { 0.0 } else { -height };
        let next = if self.falling { self.offset + step } else { self.offset - step }.trunc();
        let turned = if self.falling { next > limit } else { next <= limit };
        self.offset = if turned { limit.trunc() } else { next };
        if turned {
            self.falling = !self.falling;
            self.turns += 1;
        }
        if self.is_over() {
            self.offset = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_jumps_swings_between_shrinking_heights_and_lands() {
        let mut wiggle = Wiggle::default();
        assert_eq!(wiggle.offset(), -10);
        assert!(!wiggle.advance(79.0));
        assert!(wiggle.advance(1.0));
        assert_eq!(wiggle.offset(), 0);
        let mut offsets = Vec::new();
        while !wiggle.is_over() {
            wiggle.advance(TICK_MS);
            offsets.push(wiggle.offset());
        }
        assert_eq!(offsets[..2], [-2, -8]);
        assert!(offsets.iter().all(|offset| (-8..=0).contains(offset)));
        assert_eq!((offsets.last(), wiggle.advance(TICK_MS)), (Some(&0), false));
    }
}
