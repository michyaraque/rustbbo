use ui::desktop::Pointer;
use ui::skin::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    Idle,
    Over,
    Pressed,
}

#[derive(Debug, Clone)]
struct Spot<T> {
    area: Rect,
    target: T,
    pointer: Pointer,
}

#[derive(Debug)]
pub struct Pad<T> {
    spots: Vec<Spot<T>>,
    at: (i32, i32),
    pressed: Option<T>,
}

impl<T> Default for Pad<T> {
    fn default() -> Self {
        Self { spots: Vec::new(), at: (-1, -1), pressed: None }
    }
}

impl<T: Copy + PartialEq> Pad<T> {
    pub fn clear(&mut self) {
        self.spots.clear();
    }

    pub fn place(&mut self, area: Rect, target: T, pointer: Pointer) {
        self.spots.push(Spot { area, target, pointer });
    }

    fn under(&self, (x, y): (i32, i32)) -> Option<T> {
        self.spots.iter().rev().find(|spot| spot.area.contains(x, y)).map(|spot| spot.target)
    }

    pub fn hover(&mut self, at: (i32, i32)) {
        self.at = at;
    }

    pub fn press(&mut self, at: (i32, i32)) {
        self.at = at;
        self.pressed = self.under(at);
    }

    pub fn release(&mut self, at: (i32, i32)) -> Option<T> {
        self.at = at;
        let pressed = self.pressed.take()?;
        (self.under(at) == Some(pressed)).then_some(pressed)
    }

    pub fn touch(&self, target: T) -> Touch {
        match (self.under(self.at) == Some(target), self.pressed == Some(target)) {
            (true, true) => Touch::Pressed,
            (true, false) => Touch::Over,
            (false, _) => Touch::Idle,
        }
    }

    pub fn claims(&self) -> impl Iterator<Item = (Rect, Pointer)> + '_ {
        self.spots.iter().map(|spot| (spot.area, spot.pointer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_answers_only_when_it_is_released_where_it_was_pressed() {
        let mut pad = Pad::default();
        pad.place(Rect::new(0, 0, 10, 10), 1, Pointer::Hand);
        pad.place(Rect::new(20, 0, 10, 10), 2, Pointer::Hand);
        pad.press((5, 5));
        assert_eq!((pad.touch(1), pad.touch(2)), (Touch::Pressed, Touch::Idle));
        assert_eq!(pad.release((25, 5)), None);
        pad.press((25, 5));
        assert_eq!(pad.release((22, 3)), Some(2));
        assert_eq!(pad.touch(2), Touch::Over);
        assert_eq!(pad.release((22, 3)), None);
    }
}
