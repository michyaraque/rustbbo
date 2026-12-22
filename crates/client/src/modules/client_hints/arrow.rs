use ui::skin::Rect;

const GAP: f32 = 10.0;
const START_DISTANCE: f32 = 400.0;
const STEP: f32 = 15.0;
const STEPS_PER_SECOND: f32 = 60.0;
const SWING: f32 = 5.0;
const SWING_SPEED: f64 = 0.003;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Arrow {
    y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub facing: Facing,
}

fn swing(now_ms: f64) -> f32 {
    SWING * (now_ms * SWING_SPEED).sin().abs() as f32
}

impl Arrow {
    pub fn update(&mut self, target: Rect, (width, height): (f32, f32), stage_height: f32, now_ms: f64, dt: f32) -> Placed {
        let step = STEP * STEPS_PER_SECOND * dt;
        let top = target.y as f32;
        let facing = if top - height - GAP > 0.0 {
            let rest = top - height;
            if self.y == 0.0 {
                self.y = (rest - START_DISTANCE).max(STEP);
            }
            self.y = if rest - self.y > STEP + GAP { self.y + step } else { rest - GAP - swing(now_ms) };
            Facing::Down
        } else {
            let rest = top + target.h as f32;
            if self.y == 0.0 {
                self.y = (stage_height - height).min(START_DISTANCE);
            }
            self.y = if rest - self.y > STEP + GAP { self.y - step } else { rest + GAP + swing(now_ms) };
            Facing::Up
        };
        Placed { x: target.x as f32 + (target.w as f32 - width) / 2.0, y: self.y, facing }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn the_arrow_falls_onto_its_target_and_swings_above_it() {
        let mut arrow = Arrow::default();
        let target = Rect::new(100, 600, 40, 40);
        let first = arrow.update(target, (20.0, 30.0), 700.0, 0.0, FRAME);
        assert_eq!(first, Placed { x: 110.0, y: 185.0, facing: Facing::Down });
        for _ in 0..60 {
            arrow.update(target, (20.0, 30.0), 700.0, 0.0, FRAME);
        }
        assert_eq!(arrow.update(target, (20.0, 30.0), 700.0, 0.0, FRAME).y, 560.0);
        let swung = arrow.update(target, (20.0, 30.0), 700.0, 500.0, FRAME).y;
        assert!((555.0..560.0).contains(&swung), "{swung}");
    }

    #[test]
    fn a_target_at_the_top_is_pointed_at_from_below() {
        let mut arrow = Arrow::default();
        let placed = arrow.update(Rect::new(0, 5, 40, 20), (20.0, 30.0), 700.0, 0.0, FRAME);
        assert_eq!((placed.facing, placed.y), (Facing::Up, 35.0));
    }
}
