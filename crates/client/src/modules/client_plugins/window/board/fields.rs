//! The fields of a view where the user writes.

use plugins::ui::{Change, Kind, PartValue, Touch, Widget};
use ui::layout::Node;

use super::super::names::Name;
use super::{Board, parts, visit};
use crate::host::{Ctx, Focus};
use crate::modules::client_plugins::NAME;

const CARET: &str = "caret";
const TEXT_COLOR: &str = "text_color";
const FAINT: &str = "0x8a8a8a";

pub struct Field<'a> {
    pub id: u32,
    value: &'a str,
    placeholder: &'a str,
}

pub fn fields(widgets: &[Widget]) -> Vec<Field<'_>> {
    let mut found = Vec::new();
    visit(widgets, &mut |widget| {
        if let Kind::Input { value, placeholder, .. } = &widget.kind {
            found.push(Field { id: widget.id, value, placeholder });
        }
        found.extend(parts(widget).iter().filter_map(|part| match &part.value {
            PartValue::Field(value) => Some(Field { id: part.id, value, placeholder: "" }),
            _ => None,
        }));
    });
    found
}

impl Board {
    fn name_of(&self, id: u32) -> Option<&'static str> {
        self.seat.field(self.fields.iter().position(|field| *field == id)?)
    }

    pub(super) fn focused(&self, ctx: &Ctx) -> Option<u32> {
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.owner == NAME)?;
        self.fields.get(self.seat.index(focus.field)?).copied()
    }

    /// Whether the keyboard has gone to another field since the last time, so that they have to be written again.
    pub fn turns_field(&mut self, ctx: &Ctx) -> bool {
        let focused = self.focused(ctx);
        std::mem::replace(&mut self.marked, focused) != focused
    }

    pub fn write_fields(&self, ctx: &Ctx, root: &mut Node) {
        let focused = self.focused(ctx);
        for field in fields(&self.widgets) {
            let Some(node) = root.find_mut(&Name::Field(field.id).to_string()) else { continue };
            let is_focused = focused == Some(field.id);
            let is_faint = field.value.is_empty() && !is_focused && !field.placeholder.is_empty();
            let text = if is_faint { field.placeholder } else { field.value };
            text.clone_into(&mut node.caption);
            node.vars.insert(CARET.into(), if is_focused { "true" } else { "false" }.into());
            if is_faint {
                node.vars.insert(TEXT_COLOR.into(), FAINT.into());
            }
        }
    }

    pub fn focus(&mut self, ctx: &mut Ctx, id: u32) {
        let value = fields(&self.widgets).into_iter().find(|field| field.id == id).map(|field| field.value.to_owned());
        if let (Some(value), Some(name)) = (value, self.name_of(id)) {
            self.typed.clone_from(&value);
            ctx.state.focus = Some(Focus::new(NAME, name, value));
        }
    }

    /// The text of the field that is being written, when it has changed.
    pub fn typed(&mut self, ctx: &Ctx) -> Option<Touch> {
        let id = self.focused(ctx)?;
        let text = &ctx.state.focus.as_ref()?.text;
        if *text == self.typed {
            return None;
        }
        self.typed.clone_from(text);
        Some(Touch { id, change: Change::Text(text.clone()) })
    }

    /// Writes in the field what the plugin left in its value, when it is not what the user wrote.
    pub fn agree(&mut self, ctx: &mut Ctx) {
        let Some(id) = self.focused(ctx) else { return };
        let Some(field) = fields(&self.widgets).into_iter().find(|field| field.id == id) else { return };
        if field.value != self.typed {
            self.typed = field.value.to_owned();
            if let Some(focus) = ctx.state.focus.as_mut() {
                *focus = Focus::new(NAME, focus.field, self.typed.clone());
            }
        }
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        if self.focused(ctx).is_some() {
            ctx.state.focus = None;
        }
    }

    pub fn owns(&self, focus: &Focus) -> bool {
        focus.owner == NAME && self.seat.index(focus.field).is_some()
    }
}
