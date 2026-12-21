use ui::window::{Frame, Window};

const WHEEL_STEP: i32 = 21;
const CLOSE: &str = "header_button_close";

#[derive(Default)]
pub struct Drag {
    grab: Option<(i32, i32)>,
}

impl Drag {
    pub fn press(&mut self, window: &Window, frame: &Frame, x: i32, y: i32) -> bool {
        if !window.accepts(frame, x, y) {
            return false;
        }
        if window.drag_handle(x, y) {
            self.grab = Some((x - window.origin.0, y - window.origin.1));
        }
        true
    }

    pub fn hover(&self, window: &mut Window, x: i32, y: i32) {
        if let Some((dx, dy)) = self.grab {
            window.origin = (x - dx, y - dy);
        }
        window.hover(x, y, false);
    }

    pub fn release(&mut self) {
        self.grab = None;
    }
}

pub fn clicked(window: &Window, frame: &Frame, x: i32, y: i32) -> Option<Vec<String>> {
    if !window.accepts(frame, x, y) {
        return None;
    }
    Some(window.hit(x, y).filter(|_| !window.is_disabled_at(x, y)).unwrap_or_default())
}

pub fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

pub fn is_close(path: &[String]) -> bool {
    has(path, CLOSE)
}

pub fn wheel(window: &mut Window, steps: i32, x: i32, y: i32) {
    window.scroll_at(x, y, -steps * WHEEL_STEP);
}
