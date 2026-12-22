use ui::window::Window;

use super::NAME;
use crate::host::{Focus, State};
use crate::windows::dialog::{Caret, show_input};

const TEXT_COLOR: &str = "text_color";
const TYPED_COLOR: &str = "0x000000";
const REFUSED_COLOR: &str = "0xff0000";
const MAX_CHARS: &str = "max_chars";

pub struct Field {
    name: &'static str,
    text: String,
    pristine: bool,
    caret: Caret,
}

impl Field {
    pub fn new(window: &mut Window, name: &'static str, max_chars: usize) -> Self {
        let text = window.node_mut(name).map(|input| {
            input.vars.insert(MAX_CHARS.into(), max_chars.to_string().into());
            input.caption.clone()
        });
        Self { name, text: text.unwrap_or_default(), pristine: true, caret: Caret::Hidden }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_pristine(&self) -> bool {
        self.pristine
    }

    pub fn click(&mut self, state: &mut State, window: &mut Window) {
        if std::mem::take(&mut self.pristine) {
            self.text.clear();
        }
        self.color(window, TYPED_COLOR);
        state.focus = Some(Focus::new(NAME, self.name, self.text.clone()));
    }

    pub fn clear(&mut self, state: &mut State) {
        self.text.clear();
        self.pristine = true;
        self.release(state);
    }

    pub fn refuse(&mut self, state: &mut State, window: &mut Window) {
        self.pristine = true;
        self.color(window, REFUSED_COLOR);
        self.release(state);
    }

    pub fn release(&self, state: &mut State) {
        if state.focus.as_ref().is_some_and(|focus| focus.is(NAME, self.name)) {
            state.focus = None;
        }
    }

    fn color(&self, window: &mut Window, color: &'static str) {
        if let Some(input) = window.node_mut(self.name) {
            input.vars.insert(TEXT_COLOR.into(), color.into());
        }
    }

    pub fn sync(&mut self, state: &State, window: &mut Window) {
        let focus = state.focus.as_ref().filter(|focus| focus.is(NAME, self.name));
        if let Some(focus) = focus.filter(|focus| focus.text != self.text) {
            self.text.clone_from(&focus.text);
        }
        self.caret = Caret::of(focus);
        show_input(window, self.name, &self.text, self.caret);
    }
}
