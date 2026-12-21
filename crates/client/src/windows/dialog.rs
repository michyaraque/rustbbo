use ui::desktop::Frame;
use ui::window::Window;

use crate::host::Ctx;

pub struct Dialog {
    pub window: Window,
    grab: Option<(i32, i32)>,
    placed: bool,
}

impl Dialog {
    pub fn new(window: Window) -> Self {
        Self { window, grab: None, placed: false }
    }

    pub fn place(&mut self, ctx: &mut Ctx) {
        if !self.placed {
            self.placed = true;
            self.window.center(ctx.state.screen.size());
            ctx.state.ui.activate(self.window.id());
        }
    }

    pub fn press(&mut self, ui: &Frame, x: i32, y: i32) -> bool {
        let inside = self.window.accepts(ui, x, y);
        if inside && self.window.drag_handle(x, y) {
            self.grab = Some((x - self.window.origin.0, y - self.window.origin.1));
        }
        inside
    }

    pub fn release(&mut self) {
        self.grab = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) -> bool {
        let moved = self.grab.map(|(dx, dy)| (x - dx, y - dy)).filter(|&to| to != self.window.origin);
        if let Some(to) = moved {
            self.window.origin = to;
        }
        self.window.hover(x, y, false);
        moved.is_some()
    }

    pub fn clicked(&self, ui: &Frame, x: i32, y: i32) -> Option<Vec<String>> {
        self.window.accepts(ui, x, y).then(|| self.window.hit(x, y).unwrap_or_default())
    }
}

pub fn named(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    #[test]
    fn a_grabbed_dialog_follows_the_pointer_until_it_is_released() {
        let mut dialog = Dialog::new(Window::new(Node::default()));
        dialog.grab = Some((4, 6));
        assert!(dialog.hover(14, 26));
        assert_eq!(dialog.window.origin, (10, 20));
        assert!(!dialog.hover(14, 26));
        dialog.release();
        assert!(!dialog.hover(90, 90));
        assert_eq!(dialog.window.origin, (10, 20));
    }
}
