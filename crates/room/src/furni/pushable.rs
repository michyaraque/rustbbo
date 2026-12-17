use glam::DVec3;

use crate::motion::DEFAULT_UPDATE_INTERVAL;

pub const LOGIC_TYPE: &str = "furniture_pushable";
pub const ANIMATION_NOT_MOVING: i32 = 0;
const MAX_ANIMATION_COUNT: i32 = 10;

pub fn animation_value(state: i32) -> i32 {
    state % MAX_ANIMATION_COUNT
}

pub fn move_interval(state: i32) -> f64 {
    if state > 0 { DEFAULT_UPDATE_INTERVAL as f64 / (state / MAX_ANIMATION_COUNT) as f64 } else { 1.0 }
}

pub fn move_start(current: DVec3, target: DVec3) -> Option<DVec3> {
    let d = target - current;
    if d.x.abs() >= 2.0 || d.y.abs() >= 2.0 {
        return None;
    }
    if d.x.abs() > 1.0 || d.y.abs() > 1.0 {
        return Some(current + d * 0.5);
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_carries_speed_and_animation() {
        assert_eq!(animation_value(57), 7);
        assert_eq!(move_interval(57), 100.0);
        assert_eq!(move_interval(0), 1.0);
        assert!(move_interval(5).is_infinite());
    }

    #[test]
    fn near_moves_slide_and_far_moves_jump() {
        let at = DVec3::new(3.0, 3.0, 0.0);
        assert_eq!(move_start(at, DVec3::new(4.0, 3.0, 0.0)), Some(at));
        assert_eq!(move_start(at, DVec3::new(4.5, 3.0, 0.0)), Some(DVec3::new(3.75, 3.0, 0.0)));
        assert_eq!(move_start(at, DVec3::new(5.0, 3.0, 0.0)), None);
    }
}
