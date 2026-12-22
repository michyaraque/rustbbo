use glam::DVec3;

use super::Furni;
use crate::host::State;
use crate::modules::game_avatar::own_unit;

pub const LOGIC: &str = "furniture_change_state_when_step_on";
const STEPPED_ON: i32 = 1;
const EMPTY: i32 = 0;
const DIAGONALS: [i32; 2] = [45, 225];

fn covers(at: DVec3, (width, length): (f64, f64), direction: i32, target: DVec3) -> bool {
    let (width, length) = if DIAGONALS.contains(&direction.rem_euclid(360)) { (length, width) } else { (width, length) };
    target.x >= at.x && target.x < at.x + width && target.y >= at.y && target.y < at.y + length
}

#[derive(Default)]
pub struct StepOn {
    target: Option<DVec3>,
}

impl StepOn {
    pub fn follow(&mut self, state: &mut State) {
        let own = own_unit(state).and_then(|index| state.units.get(index));
        let target = own.and_then(|unit| unit.motion.destination());
        if self.target == target {
            return;
        }
        self.target = target;
        let Some(target) = target else { return };
        for furni in state.furni.floor.values_mut() {
            let Furni { step_on: Some(size), motion, visual, .. } = furni else { continue };
            let on = covers(motion.position(), *size, visual.look().direction_degrees, target);
            visual.settle_state(if on { STEPPED_ON } else { EMPTY });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_diagonal_furni_swap_their_sides_like_the_reference() {
        let at = DVec3::new(4.0, 4.0, 0.0);
        let on = |direction, x, y| covers(at, (1.0, 2.0), direction, DVec3::new(x, y, 0.0));
        assert!(on(0, 4.0, 5.0) && !on(0, 5.0, 4.0));
        assert!(on(90, 4.0, 5.0) && !on(90, 5.0, 4.0));
        assert!(on(45, 5.0, 4.0) && !on(45, 4.0, 5.0));
        assert!(!on(0, 3.0, 4.0));
    }
}
