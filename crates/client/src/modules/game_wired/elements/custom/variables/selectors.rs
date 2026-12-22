use proto::messages::WiredVariable;

use super::super::{Def, Logic, Request, checked, dropdown_value, p, radio_value, set_checked, set_radio};
use super::{
    GLOBAL_AND_CONTEXT, VARIABLE_SELECTION, comparison, finalize_picker, finalize_value, init_value, long, picked_id, picker, selected,
    value_id, value_of, value_section,
};
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, section,
};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::{Init, OPTION_VARIABLE};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter};

fn sort_options(variable: Option<&WiredVariable>) -> Vec<DropdownOption> {
    let option = |i: i32| DropdownOption::new(i, p(&format!("variables.sort_by.{i}")));
    let mut options = Vec::new();
    if variable.is_none_or(|v| v.has_value) {
        options.extend([option(0), option(1)]);
    }
    if variable.is_none_or(|v| v.can_read_creation_time) {
        options.extend([option(2), option(3)]);
    }
    if variable.is_none_or(|v| v.can_read_last_update_time) {
        options.extend([option(4), option(5)]);
    }
    options
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableFilter {
    target: i32,
    picker: ControlId,
    sort: ControlId,
    value: ControlId,
}

impl VariableFilter {
    fn build_for(form: &mut Form, target: i32) -> Self {
        let picker = picker(form);
        let sort = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible)));
        let (value, value_block) = value_section(form, Some("setfilter"), (1, 1000), false, (0, 0));
        form.blocks.extend([
            section(Caption::key(VARIABLE_SELECTION), Block::Control(picker)),
            section(p("variables.sort_by"), Block::Control(sort)),
            value_block,
        ]);
        Self { target, picker, sort, value }
    }

    fn init_sorting(&self, form: &mut Form, sort: i32) {
        let variable = selected(form, self.picker);
        let Some(d) = form.dropdown_mut(self.sort) else { return };
        let sort = if sort == -1 { d.selected } else { sort };
        d.reinit(sort_options(variable.as_ref()), sort);
    }
}

macro_rules! variable_filter {
    ($name:ident, $target:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(VariableFilter);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(VariableFilter::build_for(form, $target))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                let f = &self.0;
                let variable = def.def.variable_ids.first().map_or("", String::as_str);
                if let Some(p) = form.variable_mut(f.picker) {
                    p.init(def.variables(), PickFilter::Sortable, variable, f.target);
                }
                let option = def.int(2);
                let (reference, literal) = if option == 0 { (NO_VARIABLE_ID, def.int(0)) } else { (def.variable(1), 1) };
                let init = Init { variable_id: reference, target: def.int(3), option, literal, primary: None, same_holder: false };
                init_value(def, form, f.value, &GLOBAL_AND_CONTEXT, init);
                f.init_sorting(form, def.int(1));
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                let (option, number, target, _) = value_of(form, self.0.value);
                vec![number, dropdown_value(form, self.0.sort), option, target]
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                vec![picked_id(form, self.0.picker), value_id(form, self.0.value)]
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                if control == self.0.picker {
                    self.0.init_sorting(form, -1);
                }
                Request::None
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                finalize_picker(form, self.0.picker, history);
                finalize_value(form, self.0.value, history);
            }
        }
    };
}

variable_filter!(FurniVariableFilter, sources::FURNI);
variable_filter!(UserVariableFilter, sources::USERS);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithVariable {
    source: i32,
    picker: ControlId,
    by_value: ControlId,
    comparison: ControlId,
    value: ControlId,
}

impl WithVariable {
    fn build_for(form: &mut Form, source: i32) -> Self {
        let picker = picker(form);
        let by_value = form.add(Control::Checks(Checks::new(vec![(0, p("variables.value_settings.select_by_value"))])));
        let comparison = comparison(form);
        let (value, value_block) = value_section(form, Some("variables.reference_value"), (i32::MIN, i32::MAX), true, (0, 0));
        form.blocks.extend([
            section(p("variables.variable_selection"), Block::Control(picker)),
            section(p("choose_type"), Block::Control(by_value)),
            section(p("comparison_selection"), Block::Control(comparison)),
            value_block,
        ]);
        Self { source, picker, by_value, comparison, value }
    }

    fn refresh(&self, form: &mut Form) {
        let has_value = selected(form, self.picker).is_some_and(|v| v.has_value);
        form.set_section_disabled(self.by_value, !has_value);
        let shown = has_value && checked(form, self.by_value, 0);
        form.set_section_disabled(self.comparison, !shown);
        form.set_section_disabled(self.value, !shown);
    }
}

macro_rules! with_variable {
    ($name:ident, $source:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(WithVariable);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(WithVariable::build_for(form, $source))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                let w = &self.0;
                if let Some(p) = form.variable_mut(w.picker) {
                    p.init(def.variables(), PickFilter::Any, def.variable(0), w.source);
                }
                set_radio(form, w.comparison, def.int(0));
                let has_value = selected(form, w.picker).is_some_and(|v| v.has_value);
                let (mut mode, mut literal, mut reference) = (def.int(1), def.int(3), def.variable(1));
                if mode == 0 || !has_value {
                    reference = NO_VARIABLE_ID;
                    literal = 0;
                    mode = 0;
                } else if mode == 1 {
                    reference = NO_VARIABLE_ID;
                } else {
                    literal = 0;
                }
                set_checked(form, w.by_value, 0, mode != 0);
                let same_holder = def.def.int_params.len() > 5 && def.int(5) != 0;
                let init =
                    Init { variable_id: reference, target: def.int(4), option: mode - 1, literal, primary: Some(w.source), same_holder };
                init_value(def, form, w.value, &GLOBAL_AND_CONTEXT, init);
                w.refresh(form);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                let w = &self.0;
                let (option, number, target, on_target) = value_of(form, w.value);
                let by_value = checked(form, w.by_value, 0);
                let mut params = vec![radio_value(form, w.comparison), if by_value { option + 1 } else { 0 }];
                long(&mut params, number);
                params.push(target);
                params.push(i32::from(by_value && option == OPTION_VARIABLE && on_target));
                params
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                vec![picked_id(form, self.0.picker), value_id(form, self.0.value)]
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                if control == self.0.picker || control == self.0.by_value {
                    self.0.refresh(form);
                }
                Request::None
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                finalize_picker(form, self.0.picker, history);
                finalize_value(form, self.0.value, history);
            }
        }
    };
}

with_variable!(FurniWithVariable, sources::FURNI);
with_variable!(UsersWithVariable, sources::USERS);
