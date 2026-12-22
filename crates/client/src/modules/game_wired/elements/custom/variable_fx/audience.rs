use proto::messages::WiredVariable;

use super::super::super::super::controls::NumberInput;
use super::super::super::super::form::{Block, Caption, Checks, Control, ControlId, DetachedId, Form, List, Padded, PaddedFrame, Text};
use super::super::super::super::sources::USERS;
use super::super::variables::picker;
use super::super::{checked, number, number_value, set_checked, set_number};
use super::state::{Audience, Visibility};
use crate::modules::game_wired::varpick::PickFilter;

const WIDTH: i32 = 300;
const PADDING: (i32, i32) = (8, 8);
const VALUE_WIDTH: i32 = 45;
const SELECT_VALUE: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudiencePopup {
    frame: DetachedId,
    picker: ControlId,
    by_value: ControlId,
    value: ControlId,
    save: ControlId,
    cancel: ControlId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupEvent {
    Ignored,
    Handled,
    Saved(Audience),
}

fn popup(name: &str) -> Caption {
    Caption::params(format!("variablefx.audience_popup.{name}"))
}

impl AudiencePopup {
    pub fn build(form: &mut Form) -> Self {
        let picker = picker(form);
        let by_value = form.add(Control::Checks(Checks::new(vec![(SELECT_VALUE, popup("select_value"))])));
        let value = number(form, NumberInput::new(0, i32::MIN, i32::MAX, VALUE_WIDTH, 0, false).with_prefixed_notations());
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(popup("value")) };
        let row = List::line(vec![Block::Text(label), Block::Control(value)]).keyed(value);
        let save = form.add(Control::Button(popup("save")));
        let cancel = form.add(Control::Button(Caption::key("cancel")));
        let spacing = form.metrics().generic_vertical_spacing;
        let list = List::vertical(vec![Block::Control(picker), Block::Control(by_value), Block::List(row)]).spaced(spacing);
        let buttons = List::line(vec![Block::Control(save), Block::Control(cancel)]).spaced(form.metrics().button_row_spacing);
        let blocks = vec![Padded::block(PaddedFrame::Plain, PADDING, Block::List(list)), Block::List(buttons)];
        let frame = form.detach(popup("title"), WIDTH, blocks);
        form.recenter_detached(frame);
        Self { frame, picker, by_value, value, save, cancel }
    }

    pub fn open(&self, form: &mut Form, variables: &[WiredVariable], audience: &Audience) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(variables, PickFilter::NoExecutionContext, &audience.variable, USERS);
        }
        set_checked(form, self.by_value, SELECT_VALUE, audience.visibility == Visibility::HasVariableValue);
        set_number(form, self.value, audience.value);
        self.refresh(form);
        form.show_detached(self.frame, true);
    }

    fn selected(&self, form: &mut Form) -> Option<WiredVariable> {
        form.variable_mut(self.picker).and_then(|p| p.selected())
    }

    fn refresh(&self, form: &mut Form) {
        let selected = self.selected(form);
        let has_value = selected.as_ref().is_some_and(|v| v.has_value);
        if let Some(checks) = form.checks_mut(self.by_value) {
            if !has_value {
                checks.set(SELECT_VALUE, false);
            }
            checks.set_disabled(SELECT_VALUE, !has_value);
        }
        let by_value = checked(form, self.by_value, SELECT_VALUE);
        form.set_section_disabled(self.value, !by_value);
        form.set_section_disabled(self.save, selected.is_none());
    }

    pub fn picker(&self) -> ControlId {
        self.picker
    }

    pub fn changed(&self, form: &mut Form, control: ControlId) -> PopupEvent {
        if control == self.picker || control == self.by_value {
            self.refresh(form);
            return PopupEvent::Handled;
        }
        if control == self.cancel {
            form.show_detached(self.frame, false);
            return PopupEvent::Handled;
        }
        if control != self.save {
            return if control == self.value { PopupEvent::Handled } else { PopupEvent::Ignored };
        }
        let Some(variable) = self.selected(form) else { return PopupEvent::Handled };
        form.show_detached(self.frame, false);
        let by_value = checked(form, self.by_value, SELECT_VALUE) && variable.has_value;
        PopupEvent::Saved(Audience {
            visibility: if by_value { Visibility::HasVariableValue } else { Visibility::HasVariable },
            variable: variable.id,
            value: if by_value { number_value(form, self.value) } else { 0 },
        })
    }
}
