const PERIOD_MS: f32 = 15_000.0;
const TICK_MS: f32 = 25.0;
const TICKS: i32 = 26;
const TRAVEL_TICKS: f32 = 20.0;
const LEFT: i32 = 3;
const RIGHT: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shine {
    pub x: i32,
    pub width: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Flash {
    elapsed: f32,
    running: bool,
}

impl Flash {
    pub fn advance(&mut self, dt: f32) {
        self.elapsed += dt * 1000.0;
        while self.elapsed >= PERIOD_MS {
            self.elapsed -= PERIOD_MS;
            self.running = true;
        }
    }

    pub fn shine(self, width: i32, image: i32) -> Option<Shine> {
        let tick = (self.elapsed / TICK_MS) as i32;
        if !self.running || tick >= TICKS {
            return None;
        }
        let travel = width - LEFT - RIGHT - image;
        let frame = (tick - 1).max(0) as f32;
        let x = (LEFT as f32 + frame / TRAVEL_TICKS * travel as f32).round() as i32;
        let width = if x > travel { width - RIGHT - x } else { image };
        Some(Shine { x, width })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: f32) -> Option<Shine> {
        let mut flash = Flash::default();
        flash.advance((PERIOD_MS + ms) / 1000.0);
        flash.shine(192, 46)
    }

    #[test]
    fn the_shine_waits_for_its_first_period() {
        let mut flash = Flash::default();
        flash.advance(1.0);
        assert_eq!(flash.shine(192, 46), None);
    }

    #[test]
    fn the_shine_crosses_the_bar_and_is_cut_at_its_end() {
        assert_eq!(at(1.0), Some(Shine { x: 3, width: 46 }));
        assert_eq!(at(26.0 + 10.0 * TICK_MS), Some(Shine { x: 73, width: 46 }));
        assert_eq!(at(1.0 + 25.0 * TICK_MS), Some(Shine { x: 170, width: 18 }));
        assert_eq!(at(1.0 + 26.0 * TICK_MS), None);
    }
}
