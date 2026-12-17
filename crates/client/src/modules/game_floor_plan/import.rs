use ui::layout::Node;
use ui::window::{Context, Window};

pub const DATA: &str = "data";
const SAVE: &str = "save";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportClick {
    Close,
    Revert,
    Save,
    Data,
}

pub fn classify(path: &[String]) -> Option<ImportClick> {
    path.iter().rev().find_map(|n| match n.as_str() {
        "header_button_close" => Some(ImportClick::Close),
        "revert" => Some(ImportClick::Revert),
        SAVE => Some(ImportClick::Save),
        DATA => Some(ImportClick::Data),
        _ => None,
    })
}

pub struct ImportExportDialog {
    pub window: Window,
    pub drag: Option<(i32, i32)>,
    pub text: String,
    pub raise: bool,
    caret: bool,
}

impl ImportExportDialog {
    pub fn new(layout: &Node, screen: (i32, i32)) -> Self {
        let mut window = Window::new(layout.clone()).in_context(Context::Desktop);
        window.visible = false;
        window.arrange();
        let r = window.root.rect;
        window.origin = ((screen.0 - r.w) / 2 - r.x, (screen.1 - r.h) / 2 - r.y);
        Self { window, drag: None, text: String::new(), raise: false, caret: false }
    }

    pub fn set_text(&mut self, text: String) {
        self.window.caption(DATA, text.as_str());
        self.text = text;
    }

    pub fn show_caret(&mut self, focused: bool) {
        if self.caret == focused {
            return;
        }
        self.caret = focused;
        if let Some(node) = self.window.node_mut(DATA) {
            node.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
    }

    pub fn enable_save(&mut self, enabled: bool) {
        self.window.enable(SAVE, enabled);
    }

    pub fn save_enabled(&self) -> bool {
        self.window.root.find(SAVE).is_some_and(|n| n.state != ui::skin::State::Disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_clicks_follow_the_reference_names() {
        let path = |n: &str| vec![String::new(), n.to_string()];
        assert_eq!(classify(&path("revert")), Some(ImportClick::Revert));
        assert_eq!(classify(&path("save")), Some(ImportClick::Save));
        assert_eq!(classify(&path("header_button_close")), Some(ImportClick::Close));
        assert_eq!(classify(&path("data")), Some(ImportClick::Data));
    }
}
