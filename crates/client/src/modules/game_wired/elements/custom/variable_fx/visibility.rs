use proto::messages::WiredVariable;

use super::super::super::super::controls::NumberInput;
use super::super::super::super::form::{
    Block, Caption, Checks, Control, ControlId, DropdownOption, Form, List, Padded, PaddedFrame, Radio, RadioItem, Text, collapsible,
};
use super::super::super::super::sources::USERS;
use super::super::placeholders::{set_subvariable_mask, subvariable_mask};
use super::super::{checked, dropdown, dropdown_value, named_number, number_value, p, radio_value, set_checked, set_number, set_radio};
use super::state::{DURATION, EditorState, SHOW_ALWAYS, SHOW_NEVER, SHOW_ON_CHANGE, Visibility};
use crate::modules::game_wired::variables::value_with_string;

const DEFAULT_DURATION: i32 = 3000;
const DURATION_WIDTH: i32 = 45;
const CHANGES: i32 = 4;
const CHANGE_COLUMNS: usize = 2;
const OPTIONS_PADDING: (i32, i32) = (6, 5);
const HOVER: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilitySettings {
    mode: ControlId,
    changes: ControlId,
    duration: ControlId,
    hover: ControlId,
    audience: ControlId,
}

fn fx(name: &str) -> Caption {
    p(&format!("variablefx.{name}"))
}

fn variable_audience(state: &EditorState, variables: &[WiredVariable]) -> Caption {
    let audience = &state.audience;
    if audience.variable.is_empty() {
        return fx("visibility.has_variable");
    }
    let named = |name: &str| Caption::Params {
        key: "wiredfurni.params.variablefx.visibility.has_variable.named".into(),
        params: vec![("variable", name.to_string())],
    };
    let Some(variable) = variables.iter().find(|v| v.id == audience.variable) else { return named(&audience.variable) };
    if audience.visibility != Visibility::HasVariableValue {
        return named(&variable.name);
    }
    let value = value_with_string(variable, audience.value).unwrap_or_else(|| audience.value.to_string());
    Caption::Params {
        key: "wiredfurni.params.variablefx.visibility.has_variable.value".into(),
        params: vec![("variable", variable.name.clone()), ("value", value)],
    }
}

fn audience_options(state: &EditorState, variables: &[WiredVariable]) -> Vec<DropdownOption> {
    let mut options = Vec::with_capacity(4);
    if state.source == USERS {
        options.push(DropdownOption::new(Visibility::OnlyUser.id(), fx("visibility.only_user")));
        options.push(DropdownOption::new(Visibility::GameTeam.id(), fx("visibility.game_team")));
    }
    let by_value = state.audience.visibility == Visibility::HasVariableValue;
    let by_variable = if by_value { Visibility::HasVariableValue } else { Visibility::HasVariable };
    options.push(DropdownOption::new(by_variable.id(), variable_audience(state, variables)));
    options.push(DropdownOption::new(Visibility::Everyone.id(), fx("visibility.everyone")));
    options
}

impl VisibilitySettings {
    pub fn build(form: &mut Form) -> Self {
        let mut changes = Checks::new((0..CHANGES).map(|i| (i, fx(&format!("update_mask.{}", i + 1)))).collect());
        changes.columns = CHANGE_COLUMNS;
        let changes = form.add(Control::Checks(changes));
        let duration = NumberInput::new(DEFAULT_DURATION, DURATION.0, DURATION.1, DURATION_WIDTH, 0, false);
        let (duration, duration_row) = named_number(form, duration, "wiredfurni.params.variablefx.show_duration");
        let hover = form.add(Control::Checks(Checks::new(vec![(HOVER, fx("mouse_hover"))])));
        let options = List::vertical(vec![Block::Control(changes), Block::Splitter, duration_row, Block::Splitter, Block::Control(hover)]);
        let mut on_change = RadioItem::text(SHOW_ON_CHANGE, fx("show_mode.when_variable_changes"));
        on_change.under = Some(Padded::block(PaddedFrame::Border, OPTIONS_PADDING, Block::List(options)));
        let modes =
            vec![RadioItem::text(SHOW_ALWAYS, fx("show_mode.always")), on_change, RadioItem::text(SHOW_NEVER, fx("show_mode.never"))];
        let mode = form.add(Control::Radio(Radio::grid(modes, 1)));
        let audience = dropdown(form, Vec::new());
        let named = List::row(vec![Block::Text(Text::stretch(fx("visibility.audience"))), Block::Control(audience)]);
        let open = form.add(Control::Expand(false));
        let content = Block::List(List::vertical(vec![Block::Control(mode), Block::List(named)]));
        form.blocks.push(collapsible(fx("visibility"), content, open));
        Self { mode, changes, duration, hover, audience }
    }

    pub fn owns(&self, control: ControlId) -> bool {
        [self.mode, self.changes, self.duration, self.hover, self.audience].contains(&control)
    }

    pub fn picks_variable(&self, form: &Form, control: ControlId) -> bool {
        let chosen = dropdown_value(form, self.audience);
        control == self.audience && [Visibility::HasVariable.id(), Visibility::HasVariableValue.id()].contains(&chosen)
    }

    pub fn show(&self, form: &mut Form, state: &EditorState, variables: &[WiredVariable]) {
        if let Some(d) = form.dropdown_mut(self.audience) {
            d.reinit(audience_options(state, variables), state.audience.visibility.id());
        }
        set_radio(form, self.mode, state.show_mode);
        set_checked(form, self.hover, HOVER, state.on_hover);
        set_subvariable_mask(form, self.changes, state.change_mask);
        set_number(form, self.duration, state.duration);
    }

    pub fn apply(&self, form: &Form, state: &mut EditorState) {
        state.audience.visibility.choose(dropdown_value(form, self.audience));
        state.show_mode = radio_value(form, self.mode);
        state.on_hover = checked(form, self.hover, HOVER);
        state.change_mask = subvariable_mask(form, self.changes);
        state.duration = number_value(form, self.duration);
    }
}
