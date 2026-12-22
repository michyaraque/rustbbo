use proto::messages::SetObjectData;
use ui::window::Window;

use crate::host::{Ctx, Focus};
use crate::windows::dialog::{Caret, show_input};

const OWNER: &str = "game_infostand";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub input: &'static str,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectFields {
    furni_id: i32,
    fields: Vec<Field>,
    editing: Option<&'static str>,
}

pub fn is_one_of(focus: &Focus, inputs: &[&str]) -> bool {
    focus.owner == OWNER && inputs.contains(&focus.field)
}

impl ObjectFields {
    pub fn new(furni_id: i32, fields: Vec<Field>) -> Self {
        Self { furni_id, fields, editing: None }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter()
    }

    pub fn click(&self, ctx: &mut Ctx, path: &[String]) -> bool {
        let Some(field) = self.fields.iter().find(|field| path.iter().any(|name| name == field.input)) else { return false };
        ctx.state.focus = Some(Focus::new(OWNER, field.input, field.value.clone()));
        true
    }

    pub fn follow(&mut self, focus: Option<&Focus>, window: &mut Window) {
        let focus = focus.filter(|focus| focus.owner == OWNER && self.fields.iter().any(|field| field.input == focus.field));
        let before = std::mem::replace(&mut self.editing, focus.map(|focus| focus.field));
        for field in &mut self.fields {
            let editing = focus.filter(|focus| focus.field == field.input);
            let typed = editing.filter(|focus| focus.text != field.value);
            if let Some(focus) = typed {
                field.value.clone_from(&focus.text);
            }
            if typed.is_some() || editing.is_some() != (before == Some(field.input)) {
                show_input(window, field.input, &field.value, Caret::of(editing));
            }
        }
    }

    pub fn message(&self) -> SetObjectData {
        let values = self.fields.iter().map(|field| (field.key.clone(), field.value.clone())).collect();
        SetObjectData { furni_id: self.furni_id, values }
    }
}
