use ahash::AHashMap;

use crate::animated_scalar::AnimatedScalar;

pub const STACK_SPACING: i32 = 4;

#[derive(Debug, Default)]
pub struct StackedAdditions {
    variable_fx_tops: AHashMap<i32, f64>,
}

impl StackedAdditions {
    pub fn clear_variable_fx(&mut self) {
        self.variable_fx_tops.clear();
    }

    pub fn set_variable_fx_top(&mut self, unit: i32, next_target: f64) {
        self.variable_fx_tops.insert(unit, next_target);
    }

    pub fn above_variable_fx(&self, unit: i32) -> f64 {
        self.variable_fx_tops.get(&unit).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackY {
    y: AnimatedScalar,
    target: f64,
    initialized: bool,
}

impl Default for StackY {
    fn default() -> Self {
        Self { y: AnimatedScalar::new(0.003, 0.35, 0.01, 0.004), target: 0.0, initialized: false }
    }
}

impl StackY {
    pub fn place(&mut self, target: f64, now: f64) -> i32 {
        if !self.initialized {
            self.y.snap_to(target, now);
            self.target = target;
            self.initialized = true;
        } else if self.target != target {
            self.target = target;
            self.y.set_target(target, now);
        }
        self.y.update(now);
        (self.y.value() + 0.5).floor() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_snaps_first_then_glides_to_a_new_target() {
        let mut y = StackY::default();
        assert_eq!(y.place(-30.0, 0.0), -30);
        assert_eq!(y.place(-60.0, 50.0), -30);
        let moved = y.place(-60.0, 100.0);
        assert!(moved > -60 && moved < -30);
        assert_eq!(y.place(-60.0, 2000.0), -60);
    }

    #[test]
    fn units_without_variable_fx_stack_from_the_bottom() {
        let mut s = StackedAdditions::default();
        s.set_variable_fx_top(3, -24.0);
        assert_eq!((s.above_variable_fx(3), s.above_variable_fx(4)), (-24.0, 0.0));
        s.clear_variable_fx();
        assert_eq!(s.above_variable_fx(3), 0.0);
    }
}
