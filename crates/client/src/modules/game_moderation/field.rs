use ui::layout::Node;
use ui::window::{Window, WindowId};

use crate::host::{Ctx, Focus};

const CARET: &str = "caret";

#[derive(Debug, Default)]
pub struct Field {
    pub text: String,
    placeholder: bool,
}

impl Field {
    pub fn with_placeholder(text: impl Into<String>) -> Self {
        Self { text: text.into(), placeholder: true }
    }

    pub fn is_missing(&self) -> bool {
        self.placeholder || self.text.is_empty()
    }

    pub fn set(&mut self, text: &str) {
        self.placeholder = false;
        text.clone_into(&mut self.text);
    }

    fn enter(&mut self) {
        if std::mem::take(&mut self.placeholder) {
            self.text.clear();
        }
    }

    fn sync(&mut self, node: &mut Node, typed: Option<&str>) {
        if let Some(typed) = typed.filter(|typed| *typed != self.text) {
            typed.clone_into(&mut self.text);
        }
        if node.caption != self.text {
            node.caption.clone_from(&self.text);
        }
        let caret = if typed.is_some() { "true" } else { "false" };
        if node.var(CARET) != Some(caret) {
            node.vars.insert(CARET.into(), caret.into());
        }
    }
}

#[derive(Debug, Default)]
pub struct Typing {
    window: Option<WindowId>,
}

impl Typing {
    pub fn focus(&mut self, ctx: &mut Ctx, window: &Window, name: &'static str, field: &mut Field) {
        field.enter();
        self.window = Some(window.id());
        ctx.state.focus = Some(Focus::new(ctx.module, name, field.text.clone()));
    }

    pub fn replace(&self, ctx: &mut Ctx, window: &Window, name: &'static str, field: &Field) {
        let focused = ctx.state.focus.as_mut().filter(|focus| self.window == Some(window.id()) && focus.is(ctx.module, name));
        if let Some(focus) = focused {
            *focus = Focus::new(ctx.module, name, field.text.clone());
        }
    }

    pub fn sync(&self, ctx: &Ctx, window: &mut Window, name: &str, field: &mut Field) {
        let mine = self.window == Some(window.id());
        let focus = ctx.state.focus.as_ref().filter(|focus| mine && focus.is(ctx.module, name));
        if let Some(node) = window.node_mut(name) {
            field.sync(node, focus.map(|focus| focus.text.as_str()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_of_a_field_is_not_a_message_and_goes_away_on_focus() {
        let mut field = Field::with_placeholder("Type here");
        assert!(field.is_missing());
        field.enter();
        assert_eq!((field.text.as_str(), field.is_missing()), ("", true));
        field.set("Be nice");
        field.enter();
        assert_eq!((field.text.as_str(), field.is_missing()), ("Be nice", false));
    }

    #[test]
    fn typed_text_reaches_the_field_and_its_node() {
        let (mut field, mut node) = (Field::default(), Node::default());
        field.sync(&mut node, Some("hello"));
        assert_eq!((field.text.as_str(), node.caption.as_str(), node.var(CARET)), ("hello", "hello", Some("true")));
        field.sync(&mut node, None);
        assert_eq!((node.caption.as_str(), node.var(CARET)), ("hello", Some("false")));
    }
}
