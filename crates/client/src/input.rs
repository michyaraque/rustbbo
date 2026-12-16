pub const ROOM_DRAG_THRESHOLD: f32 = 15.0;

#[derive(Debug, Clone, Copy)]
struct Press {
    start: (f32, f32),
    last: (f32, f32),
    room: bool,
    dragging: bool,
}

#[derive(Debug, Default)]
pub struct PointerInput {
    press: Option<Press>,
}

impl PointerInput {
    pub fn press(&mut self, at: (f32, f32), over_ui: bool) {
        self.press = Some(Press { start: at, last: at, room: !over_ui, dragging: false });
    }

    pub fn moved(&mut self, at: (f32, f32)) -> Option<(f32, f32)> {
        let press = self.press.as_mut().filter(|p| p.room)?;
        if !press.dragging {
            let (dx, dy) = (at.0 - press.start.0, at.1 - press.start.1);
            if dx.abs() >= ROOM_DRAG_THRESHOLD || dy.abs() >= ROOM_DRAG_THRESHOLD {
                press.dragging = true;
                press.last = at;
            }
            return None;
        }
        let delta = (at.0 - press.last.0, at.1 - press.last.1);
        press.last = at;
        (delta != (0.0, 0.0)).then_some(delta)
    }

    pub fn release(&mut self) -> bool {
        self.press.take().is_some_and(|p| !p.dragging)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drags_after_the_threshold_and_swallow_the_click() {
        let mut input = PointerInput::default();
        input.press((100.0, 100.0), false);
        assert_eq!(input.moved((110.0, 100.0)), None);
        assert_eq!(input.moved((116.0, 100.0)), None);
        assert_eq!(input.moved((120.0, 104.0)), Some((4.0, 4.0)));
        assert!(!input.release());
        input.press((100.0, 100.0), false);
        assert_eq!(input.moved((104.0, 100.0)), None);
        assert!(input.release());
        input.press((100.0, 100.0), true);
        assert_eq!(input.moved((200.0, 100.0)), None);
        assert!(input.release());
    }
}
