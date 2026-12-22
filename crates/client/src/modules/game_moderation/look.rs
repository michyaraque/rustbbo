use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::{autosize, text_height};

pub struct Look<'a> {
    pub ui: &'a UiContent,
    pub texts: &'a Variables,
    pub cache: &'a mut TextCache,
}

impl Look<'_> {
    pub fn text_height(&mut self, node: &Node) -> i32 {
        text_height(self.ui, self.cache, node)
    }

    pub fn arrange(&mut self, window: &mut Window) {
        autosize(window, self.ui, self.cache);
    }
}

pub fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|part| part == name)
}

pub fn numbered(path: &[String], prefix: &str) -> Option<usize> {
    path.iter().find_map(|part| part.strip_prefix(prefix)?.parse().ok())
}

pub fn caption(node: &mut Node, name: &str, text: &str) {
    if let Some(found) = node.find_mut(name) {
        found.set_caption(text);
    }
}

pub fn paint(node: &mut Node, name: &str, color: u32) {
    if let Some(found) = node.find_mut(name) {
        found.color = Some(color);
    }
}

pub fn color_text(node: &mut Node, color: u32) {
    node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
}
