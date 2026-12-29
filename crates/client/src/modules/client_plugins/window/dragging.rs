const STARTS_AFTER: i32 = 6;

#[derive(Debug)]
struct Held {
    rows: u32,
    last: i32,
    moved: i32,
}

#[derive(Debug, Default)]
pub struct Dragging {
    held: Option<Held>,
    swallows_click: bool,
}

impl Dragging {
    pub fn press(&mut self, y: i32, rows: Option<u32>) {
        self.swallows_click = false;
        self.held = rows.map(|rows| Held { rows, last: y, moved: 0 });
    }

    pub fn moved_to(&mut self, y: i32) -> Option<(u32, i32)> {
        let held = self.held.as_mut()?;
        let by = held.last - y;
        held.last = y;
        held.moved += by.abs();
        (by != 0 && held.moved >= STARTS_AFTER).then_some((held.rows, by))
    }

    pub fn release(&mut self) {
        self.swallows_click = self.held.take().is_some_and(|held| held.moved >= STARTS_AFTER);
    }

    pub fn takes_click(&mut self) -> bool {
        std::mem::take(&mut self.swallows_click)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_follow_the_pointer_once_it_moved_and_the_click_after_it_is_dropped() {
        let mut dragging = Dragging::default();
        dragging.press(100, Some(3));
        assert_eq!(dragging.moved_to(97), None, "a shaking hand is still a click");
        assert_eq!(dragging.moved_to(90), Some((3, 7)));
        assert_eq!(dragging.moved_to(95), Some((3, -5)));
        dragging.release();
        assert!(dragging.takes_click() && !dragging.takes_click());
        dragging.press(100, Some(3));
        dragging.release();
        assert!(!dragging.takes_click(), "a click that did not move goes on");
        dragging.press(100, None);
        assert_eq!(dragging.moved_to(50), None, "outside a list nothing scrolls");
    }
}
