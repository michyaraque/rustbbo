use crate::scene::room_tint::RoomTint;

const COLORS: [u32; 9] = [29_371, 16_731_195, 16_764_980, 10_092_288, 29_371, 16_731_195, 16_764_980, 10_092_288, 0];
const TICKS: usize = COLORS.len() + 1;
const INTERVAL_MS: f64 = 1000.0;
const BRIGHTNESS: u8 = 176;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disco {
    started_ms: f64,
    ticks: usize,
}

impl Disco {
    pub fn new(now_ms: f64) -> Self {
        Self { started_ms: now_ms, ticks: 0 }
    }

    pub fn is_over(&self) -> bool {
        self.ticks == TICKS
    }

    pub fn tick(&mut self, now_ms: f64) -> Option<RoomTint> {
        if self.is_over() || now_ms < self.started_ms + (self.ticks + 1) as f64 * INTERVAL_MS {
            return None;
        }
        let color = COLORS.get(self.ticks).copied().unwrap_or_default();
        self.ticks += 1;
        Some(RoomTint { color, brightness: BRIGHTNESS, background_only: self.ticks == COLORS.len(), keeps_furni_lights: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_change_every_second() {
        let mut disco = Disco::new(0.0);
        assert_eq!(disco.tick(999.0), None);
        let mut tints = Vec::new();
        for second in 1..=12 {
            tints.extend(disco.tick(f64::from(second) * 1000.0));
        }
        assert_eq!((tints.len(), tints[0].color, tints[8].background_only), (10, COLORS[0], true));
        assert!(disco.is_over() && !tints[9].background_only);
    }
}
