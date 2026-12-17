const LOCATION_STACK_SIZE: usize = 25;
const BUBBLE_DROP_SPEED: f64 = 3.0;
const MAX_VERTICAL_LEAD_RATIO: f64 = 0.05;
const INITIAL_MAX_STACK: f64 = -1e6;
pub const AVATAR_OFFSET: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectRect {
    pub top: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct Anchor {
    stack: Vec<f64>,
    index: usize,
    max_stack: f64,
}

impl Default for Anchor {
    fn default() -> Self {
        Self { stack: Vec::with_capacity(LOCATION_STACK_SIZE), index: 0, max_stack: INITIAL_MAX_STACK }
    }
}

impl Anchor {
    fn add(&mut self, value: f64) {
        if self.stack.len() < LOCATION_STACK_SIZE {
            self.stack.push(value);
        } else {
            self.stack[self.index] = value;
        }
        self.index = (self.index + 1) % LOCATION_STACK_SIZE;
    }

    fn max(&self) -> f64 {
        self.stack.iter().copied().fold(f64::MIN, f64::max)
    }

    pub fn place(&mut self, rect: ObjectRect, location: (f64, f64), size: (i32, i32), clearance: i32) -> (i32, i32) {
        let offset = -(size.1 + clearance) as f64;
        self.add(location.1 - rect.top);
        let mut highest = self.max();
        if highest < self.max_stack - BUBBLE_DROP_SPEED {
            highest = self.max_stack - BUBBLE_DROP_SPEED;
        }
        self.max_stack = highest;
        let lead = (rect.height * MAX_VERTICAL_LEAD_RATIO).trunc();
        let floor = rect.top + offset - lead;
        let y = (location.1 - highest + offset).max(floor);
        ((location.0 - size.0 as f64 / 2.0) as i32, y as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_its_bottom_above_the_avatar_head() {
        let mut anchor = Anchor::default();
        let rect = ObjectRect { top: 200.0, height: 100.0 };
        assert_eq!(anchor.place(rect, (400.0, 290.0), (140, 60), AVATAR_OFFSET), (330, 130));
    }

    #[test]
    fn follows_a_lowering_head_within_the_lead_and_settles() {
        let mut anchor = Anchor::default();
        anchor.place(ObjectRect { top: 200.0, height: 100.0 }, (400.0, 290.0), (140, 60), AVATAR_OFFSET);
        let lower = ObjectRect { top: 230.0, height: 70.0 };
        assert_eq!(anchor.place(lower, (400.0, 290.0), (140, 60), AVATAR_OFFSET).1, 157);
        for _ in 0..2 * LOCATION_STACK_SIZE {
            anchor.place(lower, (400.0, 290.0), (140, 60), AVATAR_OFFSET);
        }
        assert_eq!(anchor.place(lower, (400.0, 290.0), (140, 60), AVATAR_OFFSET).1, 160);
    }

    #[test]
    fn never_leads_further_than_the_vertical_ratio() {
        let mut anchor = Anchor::default();
        anchor.place(ObjectRect { top: 0.0, height: 400.0 }, (100.0, 390.0), (100, 50), AVATAR_OFFSET);
        let (_, y) = anchor.place(ObjectRect { top: 300.0, height: 100.0 }, (100.0, 390.0), (100, 50), AVATAR_OFFSET);
        assert_eq!(y, 300 - 60 - 5);
    }
}
