use ui::edit::{Editor, Key, Modifiers, Outcome, Selection};

use crate::windows::editing::FieldId;

use super::{Access, State};

impl State {
    pub fn editing(&mut self) -> (&mut String, &mut Selection) {
        match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        }
    }

    pub fn editing_field(&self) -> FieldId {
        self.focus.as_ref().map_or(FieldId::Chat, |f| FieldId::Focus(f.owner, f.field))
    }

    fn is_reading(&self) -> bool {
        self.focus.as_ref().is_some_and(|focus| focus.access == Access::Read)
    }

    pub fn type_text(&mut self, typed: &str) -> bool {
        if self.is_reading() {
            return false;
        }
        let field = &self.text.field;
        let (text, selection) = match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        };
        Editor { text, selection, rules: &field.rules, layout: &field.layout }.insert(typed)
    }

    pub fn edit(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        if key.changes_text() && self.is_reading() {
            return Outcome::default();
        }
        let field = &self.text.field;
        let (text, selection) = match self.focus.as_mut() {
            Some(focus) => (&mut focus.text, &mut focus.selection),
            None => (&mut self.input, &mut self.input_selection),
        };
        Editor { text, selection, rules: &field.rules, layout: &field.layout }.key(key, modifiers)
    }
}
