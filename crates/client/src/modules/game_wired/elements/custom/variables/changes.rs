use super::super::{Def, Logic, Request, checked, dropdown_value, p, radio, radio_value, set_checked, set_dropdown, set_radio};
use super::targeted_picker::TargetedPicker;
use super::{
    GLOBAL_AND_CONTEXT, VARIABLE_SELECTION, finalize_value, init_value, long, selected, value_id, value_of, value_section,
};
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Text, section,
};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::{Init, OPTION_LITERAL};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter};

const VARIABLE_TYPE_REFERENCE: i32 = 2;
const VARIABLE_TYPE_DYNAMIC: i32 = 3;
const VARIABLE_TYPE_INTERNAL: i32 = 1;
const AVAILABILITY_PERMANENT_SHARED: i32 = 11;
const AVAILABILITY_REFERENCE: i32 = 20;
const AVAILABILITY_REFERENCE_SHARED: i32 = 21;

const TIME_UNIT_WIDTH: i32 = 90;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableAge {
    selection: TargetedPicker,
    compare_value: ControlId,
    comparison: ControlId,
    value: ControlId,
    unit: ControlId,
}

impl Logic for VariableAge {
    fn build(form: &mut Form) -> Self {
        let selection = TargetedPicker::build(form, PickFilter::ReadsTime, &GLOBAL_AND_CONTEXT);
        let compare_value = radio(form, &[(0, p("variables.compare_value.0")), (1, p("variables.compare_value.1"))], 2);
        let comparison = radio(form, &[(0, p("comparison.0")), (2, p("comparison.2"))], 2);
        let (value, value_block) = value_section(form, None, (i32::MIN, i32::MAX), false, (1, 1));
        let mut unit = Dropdown::new(DropdownWidth::Fixed(TIME_UNIT_WIDTH));
        unit.reinit((0..8).map(|i| DropdownOption::new(i, p(&format!("variables.duration.{i}")))).collect(), 0);
        let unit = form.add(Control::Dropdown(unit));
        let time = List::row(vec![value_block, Block::Control(unit)]);
        form.blocks.extend([
            section(p("variables.compare_value"), Block::Control(compare_value)),
            section(p("comparison_selection"), Block::Control(comparison)),
            section(p("variables.time_selection"), Block::List(time)),
        ]);
        Self { selection, compare_value, comparison, value, unit }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let target = def.int(0);
        self.selection.edit_start(def, form, target, def.variable(0));
        set_radio(form, self.comparison, def.int(1));
        set_radio(form, self.compare_value, def.int(2));
        set_dropdown(form, self.unit, def.int(5));
        let option = def.int(6);
        let variable = if option == OPTION_LITERAL { NO_VARIABLE_ID } else { def.variable(1) };
        let init = Init { variable_id: variable, target: def.int(7), option, literal: def.int(4), primary: None, same_holder: false };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
    }

    fn merged_type(&self, form: &Form, _id: usize) -> i32 {
        self.selection.target(form)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.value);
        let mut params = vec![self.selection.target(form), radio_value(form, self.comparison), radio_value(form, self.compare_value)];
        long(&mut params, number);
        params.extend([dropdown_value(form, self.unit), option, target]);
        params
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![self.selection.variable_id(form), value_id(form, self.value)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.selection.changed(form, control);
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        self.selection.finalize(form, history);
        finalize_value(form, self.value, history);
    }
}

const CREATED: i32 = 0;
const VALUE_CHANGED: i32 = 1;
const DELETED: i32 = 2;
const ORIGINS: i32 = 4;
const ORIGIN_OTHER_ROOM: i32 = 1;
const ORIGIN_EXTERNAL: i32 = 3;
const ORIGIN_INFO: [i32; 2] = [2, 3];
const PICKED_BOXES: i32 = 1;

fn mask(form: &Form, id: ControlId) -> i32 {
    form.checks(id).map_or(0, |c| c.options.iter().zip(&c.selected).filter(|(_, on)| **on).fold(0, |m, ((o, _), _)| m | (1 << o)))
}

fn set_mask(form: &mut Form, id: ControlId, mask: i32) {
    if let Some(c) = form.checks_mut(id) {
        for i in 0..c.options.len() {
            c.selected[i] = mask & (1 << c.options[i].0) != 0;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableUpdate {
    mode: ControlId,
    selection: TargetedPicker,
    options: ControlId,
    sub_options: ControlId,
    origins: ControlId,
}

impl VariableUpdate {
    fn refresh_variable(&self, form: &mut Form) {
        let v = selected(form, self.selection.picker);
        let creatable = v.as_ref().is_none_or(|v| v.can_create_and_delete);
        let reference =
            v.as_ref().is_some_and(|v| v.variable_type == VARIABLE_TYPE_REFERENCE || v.availability == AVAILABILITY_REFERENCE_SHARED);
        let smart = v.as_ref().is_some_and(|v| v.variable_type == VARIABLE_TYPE_DYNAMIC || v.variable_type == VARIABLE_TYPE_INTERNAL);
        let has_value = v.as_ref().is_none_or(|v| v.has_value);
        let shared = v.as_ref().is_some_and(|v| {
            v.target == sources::GLOBAL && (v.availability == AVAILABILITY_PERMANENT_SHARED || v.availability == AVAILABILITY_REFERENCE)
        });
        let persisted = v.as_ref().is_some_and(crate::modules::game_wired::variables::is_persisted);
        if let Some(c) = form.checks_mut(self.options) {
            c.set_disabled(CREATED, !creatable && !reference && !smart);
            c.set_disabled(VALUE_CHANGED, !has_value && !smart);
            c.set_disabled(DELETED, !creatable && !reference && !smart);
        }
        if let Some(c) = form.checks_mut(self.origins) {
            c.set_disabled(ORIGIN_OTHER_ROOM, !shared);
            c.set_disabled(ORIGIN_EXTERNAL, !persisted);
        }
    }

    fn refresh_mode(&self, form: &mut Form) {
        let picked = radio_value(form, self.mode) == PICKED_BOXES;
        form.set_section_disabled(self.selection.picker, picked);
    }
}

impl Logic for VariableUpdate {
    fn build(form: &mut Form) -> Self {
        let mode = radio(form, &[(0, p("variables.trigger_mode.0")), (PICKED_BOXES, p("variables.trigger_mode.1"))], 1);
        let (selection, picker_block) =
            TargetedPicker::build_with(form, PickFilter::Intercepts, &[], Caption::key(VARIABLE_SELECTION), None);
        let sub_options =
            form.add(Control::Checks(Checks::new((0..3).map(|i| (i, p(&format!("variables.trigger_options.1.{i}")))).collect())));
        let options = Checks::new((0..3).map(|i| (i, p(&format!("variables.trigger_options.{i}")))).collect())
            .with_under(VALUE_CHANGED, Block::Control(sub_options));
        let options = form.add(Control::Checks(options));
        let mut origins = Checks::new((0..ORIGINS).map(|i| (i, p(&format!("variables.trigger_origin.{i}")))).collect());
        for i in ORIGIN_INFO {
            let info = Text::multiline(p(&format!("variables.trigger_origin.{i}.info"))).colored(form.metrics().soft_text_color);
            origins = origins.with_under(i, Block::Text(info));
        }
        let origins = form.add(Control::Checks(origins));
        let options_open = form.add(Control::Expand(false));
        let origins_open = form.add(Control::Expand(false));
        form.blocks.extend([
            section(p("variables.trigger_mode"), Block::Control(mode)),
            picker_block,
            crate::modules::game_wired::form::collapsible(p("variables.trigger_options"), Block::Control(options), options_open),
            crate::modules::game_wired::form::collapsible(p("variables.trigger_origin"), Block::Control(origins), origins_open),
        ]);
        Self { mode, selection, options, sub_options, origins }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let variable = def.variable(0);
        let target = def.variables().iter().find(|v| v.id == variable).map_or(sources::USERS, |v| v.target);
        self.selection.edit_with(def, form, target, variable, vec![sources::FURNI, sources::USERS, sources::GLOBAL]);
        self.refresh_variable(form);
        for i in [CREATED, VALUE_CHANGED, DELETED] {
            set_checked(form, self.options, i, def.flag(i as usize));
        }
        set_mask(form, self.sub_options, def.int(3));
        let origins = if def.def.int_params.len() > 4 { def.int(4) } else { -1 };
        set_mask(form, self.origins, origins);
        let mode = def.def.int_params.len() > 5 && def.int(5) != 0;
        set_radio(form, self.mode, i32::from(mode));
        self.refresh_mode(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let all_origins = form.checks(self.origins).is_some_and(|c| (0..c.options.len()).all(|i| c.selected[i] || c.disabled[i]));
        vec![
            i32::from(checked(form, self.options, CREATED)),
            i32::from(checked(form, self.options, VALUE_CHANGED)),
            i32::from(checked(form, self.options, DELETED)),
            mask(form, self.sub_options),
            if all_origins { -1 } else { mask(form, self.origins) },
            i32::from(radio_value(form, self.mode) == PICKED_BOXES),
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![self.selection.variable_id(form)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.selection.changed(form, control);
        if control == self.selection.picker || control == self.selection.sources {
            self.refresh_variable(form);
        }
        if control == self.mode {
            self.refresh_mode(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        self.selection.finalize(form, history);
    }
}
