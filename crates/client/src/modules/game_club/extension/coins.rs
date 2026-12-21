const TRIGGER_MS: f32 = 2000.0;
const FRAME_MS: f32 = 75.0;
const IMAGES: usize = 7;
const STEPS: usize = IMAGES - 1;
const ROUNDS: usize = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CoinSpin {
    elapsed: f32,
}

impl CoinSpin {
    pub fn advance(&mut self, dt: f32) {
        self.elapsed += dt * 1000.0;
        while self.elapsed >= 2.0 * TRIGGER_MS {
            self.elapsed -= TRIGGER_MS;
        }
    }

    pub fn image(self) -> usize {
        if self.elapsed < TRIGGER_MS {
            return 0;
        }
        let tick = ((self.elapsed % TRIGGER_MS) / FRAME_MS) as usize;
        if tick < STEPS * ROUNDS { tick % STEPS } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: f32) -> usize {
        CoinSpin { elapsed: ms }.image()
    }

    #[test]
    fn the_coin_spins_twice_every_two_seconds() {
        assert_eq!(at(1000.0), 0);
        assert_eq!([at(2000.0), at(2076.0), at(2380.0), at(2451.0), at(2530.0)], [0, 1, 5, 0, 1]);
        assert_eq!([at(2830.0), at(2901.0), at(3900.0)], [5, 0, 0]);
        assert_eq!(at(4080.0), 1);
    }
}
