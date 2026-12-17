use ui::layout::Node;
use ui::window::Window;

const PREFIX: &str = "guide.bully.request.reporter";
const PARTS: [(&str, &str); 3] = [("caption_txt", "caption"), ("body_txt", "body"), ("note_txt", "note")];
const BODY_GAP: i32 = 5;

pub struct Feedback {
    pub window: Window,
    pub placed: bool,
    pub laid_out: bool,
}

pub fn key(code: &str, part: &str, exists: impl Fn(&str) -> bool) -> String {
    let specific = format!("{PREFIX}.{code}.{part}");
    if exists(&specific) { specific } else { format!("{PREFIX}.{part}") }
}

pub fn closes(path: &[String]) -> bool {
    path.iter().any(|p| p == "close_button" || p == "header_button_close")
}

impl Feedback {
    pub fn new(layout: &Node) -> Self {
        Self { window: Window::new(layout.clone()), placed: false, laid_out: false }
    }

    pub fn show(&mut self, code: &str, text: impl Fn(&str) -> Option<String>) {
        for (node, part) in PARTS {
            let key = key(code, part, |k| text(k).is_some_and(|t| !t.is_empty()));
            self.window.caption(node, text(&key).unwrap_or_default());
        }
        self.window.visible = true;
        self.laid_out = false;
    }

    pub fn layout(&mut self, caption_height: i32) {
        let Some(top) = self.window.root.find("caption_txt").map(|c| c.rect.y) else { return };
        if let Some(body) = self.window.node_mut("body_txt") {
            body.rect.y = top + caption_height + BODY_GAP;
        }
        self.window.arrange();
        self.laid_out = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specific_texts_fall_back_to_the_generic_part() {
        let exists = |k: &str| k == "guide.bully.request.reporter.sent.caption";
        assert_eq!(key("sent", "caption", exists), "guide.bully.request.reporter.sent.caption");
        assert_eq!(key("sent", "note", exists), "guide.bully.request.reporter.note");
        assert!(closes(&["frame".to_string(), "close_button".to_string()]));
    }
}
