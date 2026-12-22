use super::super::{Def, Logic, Request, dropdown_value, p, radio_value, set_radio};
use super::targeted_picker::TargetedPicker;
use super::{GLOBAL_AND_CONTEXT, comparison, finalize_value, init_value, long, value_id, value_of, value_section};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, section};
use crate::modules::game_wired::value::{Init, OPTION_VARIABLE};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableValue {
    selection: TargetedPicker,
    comparison: ControlId,
    value: ControlId,
}

impl Logic for VariableValue {
    fn build(form: &mut Form) -> Self {
        let selection = TargetedPicker::build(form, PickFilter::HasValue, &GLOBAL_AND_CONTEXT);
        let comparison = comparison(form);
        let (value, value_block) = value_section(form, Some("variables.reference_value"), (i32::MIN, i32::MAX), true, (1, 1));
        form.blocks.extend([section(p("comparison_selection"), Block::Control(comparison)), value_block]);
        Self { selection, comparison, value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let target = def.int(0);
        self.selection.edit_start(def, form, target, def.variable(0));
        set_radio(form, self.comparison, def.int(1));
        let option = def.int(2);
        let (variable, literal) = if option == 0 { (NO_VARIABLE_ID, def.int(4)) } else { (def.variable(1), 0) };
        let same_holder = def.def.int_params.len() > 6 && def.int(6) != 0;
        let init = Init { variable_id: variable, target: def.int(5), option, literal, primary: Some(target), same_holder };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
    }

    fn merged_type(&self, form: &Form, _id: usize) -> i32 {
        self.selection.target(form)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, on_target) = value_of(form, self.value);
        let mut params = vec![self.selection.target(form), radio_value(form, self.comparison), option];
        long(&mut params, number);
        params.push(target);
        params.push(i32::from(option == OPTION_VARIABLE && on_target));
        params
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![self.selection.variable_id(form), value_id(form, self.value)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if self.selection.changed(form, control) {
            let target = self.selection.target(form);
            if let Some(v) = form.value_mut(self.value) {
                v.set_primary_target(target);
            }
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        self.selection.finalize(form, history);
        finalize_value(form, self.value, history);
    }
}

pub(in crate::modules::game_wired::elements::custom) const NO_OPERAND: [i32; 3] = [103, 60, 110];

pub(in crate::modules::game_wired::elements::custom) fn operations() -> Vec<DropdownOption> {
    let op = |id: i32| Caption::key(format!("wiredfurni.params.variables.operation.{id}"));
    let mut options: Vec<DropdownOption> = (0..7).map(|i| DropdownOption::new(i, op(i))).collect();
    let advanced = [40, 41, 50, 60, 100, 101, 102, 103, 104, 105, 110, 115, 116, 117, 118, 111, 112, 113, 114, 119, 120, 121, 122];
    options.extend(advanced.iter().map(|&i| DropdownOption::advanced(i, op(i))));
    options
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeVariable {
    selection: TargetedPicker,
    operation: ControlId,
    value: ControlId,
}

impl ChangeVariable {
    fn requires_operand(&self, form: &Form) -> bool {
        !NO_OPERAND.contains(&dropdown_value(form, self.operation))
    }

    fn refresh(&self, form: &mut Form) {
        let requires = self.requires_operand(form);
        form.set_section_disabled(self.value, !requires);
    }
}

impl Logic for ChangeVariable {
    fn build(form: &mut Form) -> Self {
        let selection = TargetedPicker::build(form, PickFilter::CanWrite, &GLOBAL_AND_CONTEXT);
        let mut dropdown = Dropdown::new(DropdownWidth::Flexible);
        dropdown.show_more = Some(p("variables.operation.advanced"));
        dropdown.reinit(operations(), -1);
        let operation = form.add(Control::Dropdown(dropdown));
        let (value, value_block) = value_section(form, Some("variables.reference_value"), (i32::MIN, i32::MAX), true, (1, 1));
        form.blocks.extend([section(p("variables.operation"), Block::Control(operation)), value_block]);
        Self { selection, operation, value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let target = def.int(0);
        self.selection.edit_start(def, form, target, def.variable(0));
        let option = def.int(2);
        let (variable, literal) = if option == 0 { (NO_VARIABLE_ID, def.int(4)) } else { (def.variable(1), 0) };
        let same_holder = def.def.int_params.len() > 6 && def.int(6) != 0;
        let init = Init { variable_id: variable, target: def.int(5), option, literal, primary: Some(target), same_holder };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
        if let Some(d) = form.dropdown_mut(self.operation) {
            d.reinit(operations(), def.int(1));
        }
        self.refresh(form);
    }

    fn merged_type(&self, form: &Form, _id: usize) -> i32 {
        self.selection.target(form)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, on_target) = value_of(form, self.value);
        let requires = self.requires_operand(form);
        let mut params = vec![self.selection.target(form), dropdown_value(form, self.operation), if requires { option } else { 0 }];
        long(&mut params, number);
        params.push(target);
        params.push(i32::from(requires && option == OPTION_VARIABLE && on_target));
        params
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![self.selection.variable_id(form), value_id(form, self.value)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if self.selection.changed(form, control) {
            let target = self.selection.target(form);
            if let Some(v) = form.value_mut(self.value) {
                v.set_primary_target(target);
            }
        }
        if control == self.operation {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        self.selection.finalize(form, history);
        finalize_value(form, self.value, history);
    }
}
