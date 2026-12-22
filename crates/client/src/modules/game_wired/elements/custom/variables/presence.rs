use super::super::{Def, Logic, Request, checked, p, set_checked};
use super::targeted_picker::TargetedPicker;
use super::{GLOBAL_AND_CONTEXT, finalize_value, init_value, long, selected, value_id, value_of, value_section};
use crate::modules::game_wired::form::{Checks, Control, ControlId, Form};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::{Init, OPTION_LITERAL, OPTION_VARIABLE};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter};

const CONTEXT_ONLY: [i32; 1] = [sources::CONTEXT];

macro_rules! targeted {
    ($name:ident, $filter:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            selection: TargetedPicker,
        }

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self { selection: TargetedPicker::build(form, $filter, &CONTEXT_ONLY) }
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.selection.edit_start(def, form, def.int(0), def.variable(0));
            }

            fn merged_type(&self, form: &Form, _id: usize) -> i32 {
                self.selection.target(form)
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                vec![self.selection.target(form)]
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                vec![self.selection.variable_id(form)]
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                self.selection.changed(form, control);
                Request::None
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                self.selection.finalize(form, history);
            }
        }
    };
}

targeted!(RemoveVariable, PickFilter::Creatable { held: Vec::new(), persisted_only: false });
targeted!(HasVariable, PickFilter::NotAlwaysAvailable);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveVariable {
    selection: TargetedPicker,
    overwrite: ControlId,
    value: ControlId,
}

impl GiveVariable {
    fn refresh(&self, form: &mut Form) {
        let has_value = selected(form, self.selection.picker).is_some_and(|v| v.has_value);
        form.set_section_disabled(self.value, !has_value);
    }
}

impl Logic for GiveVariable {
    fn build(form: &mut Form) -> Self {
        let overwrite = form.add(Control::Checks(Checks::new(vec![(0, p("variables.value_settings.override_existing"))])));
        let filter = PickFilter::Creatable { held: Vec::new(), persisted_only: false };
        let (selection, block) =
            TargetedPicker::build_with(form, filter, &CONTEXT_ONLY, p("variables.variable_selection"), Some(overwrite));
        let (value, value_block) = value_section(form, Some("variables.value_settings.initial_value"), (i32::MIN, i32::MAX), true, (1, 1));
        form.blocks.extend([block, value_block]);
        Self { selection, overwrite, value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let target = def.int(0);
        self.selection.edit_start(def, form, target, def.variable(0));
        let option = def.int(4);
        let (variable, mut literal) = if option == OPTION_LITERAL { (NO_VARIABLE_ID, def.int(2)) } else { (def.variable(1), 0) };
        if !selected(form, self.selection.picker).is_some_and(|v| v.can_write_value) {
            literal = 0;
        }
        self.refresh(form);
        set_checked(form, self.overwrite, 0, def.int(3) != 0);
        let same_holder = def.def.int_params.get(6).is_none_or(|&v| v != 0);
        let init = Init { variable_id: variable, target: def.int(5), option, literal, primary: Some(target), same_holder };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
    }

    fn merged_type(&self, form: &Form, _id: usize) -> i32 {
        self.selection.target(form)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, on_target) = value_of(form, self.value);
        let mut params = vec![self.selection.target(form)];
        long(&mut params, number);
        params.extend([i32::from(checked(form, self.overwrite, 0)), option, target, i32::from(option == OPTION_VARIABLE && on_target)]);
        params
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let option = value_of(form, self.value).0;
        let value = if option == OPTION_VARIABLE { value_id(form, self.value) } else { NO_VARIABLE_ID.to_string() };
        vec![self.selection.variable_id(form), value]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if self.selection.changed(form, control) {
            let target = self.selection.target(form);
            if let Some(v) = form.value_mut(self.value) {
                v.set_primary_target(target);
            }
        }
        if control == self.selection.picker || control == self.selection.sources {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        self.selection.finalize(form, history);
        if value_of(form, self.value).0 == OPTION_VARIABLE {
            finalize_value(form, self.value, history);
        }
    }
}
