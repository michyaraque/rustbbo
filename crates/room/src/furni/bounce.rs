const STEPS: u8 = 8;
const STEP_HEIGHT: f64 = 1.0 / 16.0;
const FRAME_MS: f64 = 1000.0 / 60.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounce {
    step: u8,
    turn: Option<i32>,
    due_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hop {
    pub lift: f64,
    pub turn: Option<i32>,
}

impl Bounce {
    pub fn start(&mut self, direction: i32, now_ms: f64) {
        *self = Self { step: 1, turn: Some(direction), due_ms: now_ms };
    }

    pub fn advance(&mut self, now_ms: f64) -> Option<Hop> {
        if self.step == 0 {
            return None;
        }
        let mut turn = None;
        let mut height = self.step.saturating_sub(1);
        while self.step > 0 && now_ms >= self.due_ms {
            height = self.step;
            if height > STEPS / 2 {
                turn = turn.or(self.turn.take());
            }
            self.step = if height == STEPS { 0 } else { height + 1 };
            self.due_ms += FRAME_MS;
        }
        let lifted = if height <= STEPS / 2 { height } else { STEPS - height };
        Some(Hop { lift: f64::from(lifted) * STEP_HEIGHT, turn })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furni_turn_at_the_top_of_their_hop() {
        let mut bounce = Bounce::default();
        assert_eq!(bounce.advance(0.0), None);
        bounce.start(90, 100.0);
        let hops: Vec<Hop> = (0..12).map_while(|frame| bounce.advance(100.0 + f64::from(frame) * 16.7)).collect();
        let heights: Vec<f64> = hops.iter().map(|hop| hop.lift * 16.0).collect();
        assert_eq!(heights, [1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0]);
        assert_eq!(hops.iter().position(|hop| hop.turn == Some(90)), Some(4));
    }

    #[test]
    fn a_slow_frame_never_loses_the_turn() {
        let mut bounce = Bounce::default();
        bounce.start(180, 0.0);
        assert_eq!(bounce.advance(500.0), Some(Hop { lift: 0.0, turn: Some(180) }));
        assert_eq!(bounce.advance(516.0), None);
    }
}
