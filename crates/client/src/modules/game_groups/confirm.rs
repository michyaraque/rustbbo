use ui::layout::Node;
use ui::window::Window;

const DESCRIPTION: &str = "DESCRIPTION";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmed {
    Kick { group_id: i32, user_id: i32, block: bool },
    Deactivate { group_id: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Cancel,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|p| match p.as_str() {
        "_alert_button_ok" => Some(Answer::Ok),
        "_alert_button_cancel" | "header_button_close" => Some(Answer::Cancel),
        _ => None,
    })
}

pub struct Confirm {
    pub window: Window,
    pub action: Confirmed,
    pub placed: bool,
}

impl Confirm {
    pub fn new(template: &Node, title: &str, summary: &str, action: Confirmed) -> Self {
        let mut root = template.clone();
        root.set_caption(title);
        if let Some(text) = root.find_tag_mut(DESCRIPTION) {
            text.caption = summary.to_string();
        }
        let mut window = Window::new(root);
        window.arrange();
        Self { window, action, placed: false }
    }
}
