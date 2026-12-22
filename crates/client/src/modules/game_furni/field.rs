use ui::window::Window;

use crate::host::{Focus, State};

const CARET: &str = "caret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldChange {
    None,
    Edited,
    Left,
}

#[derive(Debug)]
pub struct Field {
    owner: &'static str,
    node: &'static str,
    text: String,
    focused: bool,
}

impl Field {
    pub fn new(owner: &'static str, node: &'static str) -> Self {
        Self { owner, node, text: String::new(), focused: false }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_focused(&self, state: &State) -> bool {
        state.focus.as_ref().is_some_and(|focus| focus.is(self.owner, self.node))
    }

    pub fn focus(&self, state: &mut State) {
        if !self.is_focused(state) {
            state.focus = Some(Focus::new(self.owner, self.node, self.text.clone()));
        }
    }

    pub fn leave(&self, state: &mut State) {
        if self.is_focused(state) {
            state.focus = None;
        }
    }

    pub fn set(&mut self, window: &mut Window, state: &mut State, text: String) {
        if self.is_focused(state) && state.focus.as_ref().is_some_and(|focus| focus.text != text) {
            state.focus = Some(Focus::new(self.owner, self.node, text.clone()));
        }
        self.text = text;
        self.show(window);
    }

    fn show(&self, window: &mut Window) {
        if let Some(node) = window.node_mut(self.node) {
            self.text.clone_into(&mut node.caption);
            node.vars.insert(CARET.into(), if self.focused { "true" } else { "false" }.into());
        }
    }

    pub fn sync(&mut self, window: &mut Window, state: &State) -> FieldChange {
        let focus = state.focus.as_ref().filter(|focus| focus.is(self.owner, self.node));
        let was_focused = std::mem::replace(&mut self.focused, focus.is_some());
        match focus {
            Some(focus) if focus.text != self.text => {
                self.text.clone_from(&focus.text);
                self.show(window);
                FieldChange::Edited
            }
            Some(_) if !was_focused => {
                self.show(window);
                FieldChange::None
            }
            None if was_focused => {
                self.show(window);
                FieldChange::Left
            }
            _ => FieldChange::None,
        }
    }
}
