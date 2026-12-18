use ui::layout::Node;
use ui::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogClick {
    Close,
    Confirm,
}

#[derive(Default)]
pub struct Dialog {
    pub window: Option<Window>,
    placed: bool,
    drag: Option<(i32, i32)>,
}

impl Dialog {
    pub fn show(&mut self, template: &Node) -> &mut Window {
        let window = self.window.get_or_insert_with(|| Window::new(template.clone()));
        window.visible = true;
        window.arrange();
        window
    }

    pub fn close(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
        self.drag = None;
    }

    pub fn center(&mut self, screen: (i32, i32)) {
        if self.placed {
            return;
        }
        if let Some(w) = self.window.as_mut() {
            let b = w.root.rect;
            w.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
            self.placed = true;
        }
    }

    pub fn press(&mut self, x: i32, y: i32) {
        if let Some(w) = self.window.as_ref().filter(|w| w.visible && w.drag_handle(x, y)) {
            self.drag = Some((x - w.origin.0, y - w.origin.1));
        }
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(w) = self.window.as_mut().filter(|w| w.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            w.origin = (x - dx, y - dy);
        }
        w.hover(x, y, false);
    }

    pub fn classify(path: &[String], confirm: &[&str], close: &[&str]) -> Option<DialogClick> {
        path.iter().rev().find_map(|p| {
            if confirm.contains(&p.as_str()) {
                Some(DialogClick::Confirm)
            } else if close.contains(&p.as_str()) {
                Some(DialogClick::Close)
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_paths_resolve_to_their_buttons() {
        let path: Vec<String> = ["frame", "ok_button"].iter().map(|s| s.to_string()).collect();
        assert_eq!(Dialog::classify(&path, &["ok_button"], &["header_button_close"]), Some(DialogClick::Confirm));
        assert_eq!(Dialog::classify(&path[..1], &["ok_button"], &["header_button_close"]), None);
    }
}
