use super::Window;
use crate::layout::Node;

const CARET: &str = "caret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caret {
    Shown,
    Hidden,
}

impl Caret {
    pub fn when(focused: bool) -> Self {
        if focused { Self::Shown } else { Self::Hidden }
    }

    fn value(self) -> &'static str {
        match self {
            Self::Shown => "true",
            Self::Hidden => "false",
        }
    }
}

impl Node {
    pub fn write_var(&mut self, key: &str, value: &str) {
        if self.var(key) != Some(value) {
            self.vars.insert(key.into(), value.into());
        }
    }

    pub fn write_caption(&mut self, text: &str) {
        if self.caption != text {
            text.clone_into(&mut self.caption);
        }
    }
}

impl Window {
    pub fn write(&mut self, path: &[&str], text: &str, caret: Caret) {
        let shown = |input: &Node| input.caption == text && input.var(CARET) == Some(caret.value());
        if self.root.node_at(path).is_none_or(shown) {
            return;
        }
        if let Some(input) = self.root.node_at_mut(path) {
            input.write_caption(text);
            input.write_var(CARET, caret.value());
        }
    }

    pub fn set_var(&mut self, path: &[&str], key: &str, value: &str) {
        if self.root.node_at(path).is_none_or(|node| node.var(key) == Some(value)) {
            return;
        }
        if let Some(node) = self.root.node_at_mut(path) {
            node.write_var(key, value);
        }
    }

    pub fn set_loading(&mut self, name: &str, loading: bool) {
        if self.root.find(name).is_some_and(|node| node.is_loading() != loading)
            && let Some(node) = self.root.find_mut(name)
        {
            node.set_loading(loading);
        }
    }

    pub fn show_at(&mut self, path: &[&str], visible: bool) {
        if self.root.node_at(path).is_some_and(|node| node.visible != visible)
            && let Some(node) = self.root.node_at_mut(path)
        {
            node.visible = visible;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_the_same_text_leaves_the_window_untouched() {
        let field = Node { name: "field".into(), kind: "text".into(), ..Node::default() };
        let mut window = Window::new(Node { children: vec![field], ..Node::default() });
        window.write(&["field"], "chair", Caret::Shown);
        let print = window.root.print();
        assert!(print.caret);
        window.write(&["field"], "chair", Caret::Shown);
        assert_eq!(window.root.print(), print);
        window.write(&["field"], "chair", Caret::Hidden);
        assert!(!window.root.print().caret);
        assert_eq!(window.root.find("field").map(|field| field.caption.as_str()), Some("chair"));
    }
}
