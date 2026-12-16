const MIN_HOLD_MS: f64 = 250.0;
const DRAG_THRESHOLD: f32 = 4.0;
const PIXELS_PER_STEP: f32 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragRotation {
    start: (f32, f32),
    started_ms: f64,
    start_direction: i32,
    anchor: Option<(f32, f32)>,
    pub direction: Option<i32>,
    pub cancelled: bool,
}

impl DragRotation {
    pub fn new(start: (f32, f32), started_ms: f64, start_degrees: i32) -> Self {
        Self { start, started_ms, start_direction: start_degrees, anchor: None, direction: None, cancelled: false }
    }

    pub fn moved(&mut self, at: (f32, f32), now_ms: f64) -> Option<i32> {
        let anchor = match self.anchor {
            Some(a) => a,
            None => {
                if (at.0 - self.start.0).hypot(at.1 - self.start.1) < DRAG_THRESHOLD {
                    return None;
                }
                if now_ms - self.started_ms < MIN_HOLD_MS {
                    self.cancelled = true;
                    return None;
                }
                self.anchor = Some(at);
                at
            }
        };
        let (dx, dy) = (at.0 - anchor.0, at.1 - anchor.1);
        let distance = dx.hypot(dy) * if dx < 0.0 { -1.0 } else { 1.0 };
        let steps = (distance / PIXELS_PER_STEP).floor() as i32;
        let direction = ((self.start_direction as f32 / 45.0).round() as i32 + steps).rem_euclid(8);
        self.direction = Some(direction);
        self.direction
    }

    pub fn look_at(direction: i32, tile: (i32, i32)) -> (i32, i32) {
        let angle = direction as f64 * std::f64::consts::FRAC_PI_4;
        (tile.0 + angle.sin().round() as i32, tile.1 - angle.cos().round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_after_holding_and_steps_every_fifty_pixels() {
        let mut quick = DragRotation::new((0.0, 0.0), 0.0, 90);
        assert_eq!(quick.moved((10.0, 0.0), 100.0), None);
        assert!(quick.cancelled);
        let mut held = DragRotation::new((0.0, 0.0), 0.0, 90);
        assert_eq!(held.moved((10.0, 0.0), 300.0), Some(2));
        assert_eq!(held.moved((61.0, 0.0), 320.0), Some(3));
        assert_eq!(held.moved((-41.0, 0.0), 340.0), Some(0));
        assert_eq!(DragRotation::look_at(2, (5, 5)), (6, 5));
        assert_eq!(DragRotation::look_at(4, (5, 5)), (5, 6));
    }
}
