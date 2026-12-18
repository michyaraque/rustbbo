use ui::layout::Node;
use ui::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteRoom,
    RemoveAllRights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmClick {
    Ok,
    Cancel,
}

pub struct Confirm {
    pub window: Window,
    pub action: ConfirmAction,
}

impl Confirm {
    pub fn new(template: &Node, action: ConfirmAction, title: String, message: String, desktop: (i32, i32)) -> Self {
        let mut window = Window::new(template.clone());
        if let Some(frame) = window.node_mut("event_window") {
            frame.set_caption(&title);
        }
        window.caption("message", message);
        window.arrange();
        let b = window.root.rect;
        window.origin = ((desktop.0 - b.w) / 2 - b.x, (desktop.1 - b.h) / 2 - b.y);
        Self { window, action }
    }

    pub fn click(path: &[String]) -> Option<ConfirmClick> {
        path.iter().rev().find_map(|n| match n.as_str() {
            "ok" => Some(ConfirmClick::Ok),
            "header_button_close" => Some(ConfirmClick::Cancel),
            _ => None,
        })
    }
}
