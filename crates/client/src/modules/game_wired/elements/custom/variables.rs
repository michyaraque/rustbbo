use proto::messages::WiredVariable;
use ui::layout::Node;

use super::super::super::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, HeaderOption, List, Text, section,
};
use super::super::super::sources::{self, SourceTypes};
use super::super::super::value::{Init, OPTION_LITERAL, OPTION_VARIABLE, ValueOrVariable};
use super::{Def, Logic, Request, checked, dropdown_value, p, radio, radio_value, set_checked, set_dropdown, set_radio};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const VARIABLE_SELECTION: &str = "wiredfurni.params.variables.variable_selection";
pub(super) const GLOBAL_AND_CONTEXT: [i32; 2] = [sources::GLOBAL, sources::CONTEXT];
const CONTEXT_ONLY: [i32; 1] = [sources::CONTEXT];
const VARIABLE_TYPE_REFERENCE: i32 = 2;
const VARIABLE_TYPE_DYNAMIC: i32 = 3;
const VARIABLE_TYPE_INTERNAL: i32 = 1;
const AVAILABILITY_PERMANENT_SHARED: i32 = 11;
const AVAILABILITY_REFERENCE: i32 = 20;
const AVAILABILITY_REFERENCE_SHARED: i32 = 21;
const COMPARISONS: [(i32, &str); 6] = [(2, ">"), (5, "\u{2265}"), (1, "="), (3, "\u{2264}"), (0, "<"), (4, "\u{2260}")];

pub(super) fn long(params: &mut Vec<i32>, value: i32) {
    params.push(if value < 0 { -1 } else { 0 });
    params.push(value);
}

pub(super) fn picker(form: &mut Form) -> ControlId {
    form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())))
}

pub(super) fn comparison(form: &mut Form) -> ControlId {
    let options: Vec<(i32, Caption)> = COMPARISONS.iter().map(|&(id, c)| (id, Caption::Raw(c.into()))).collect();
    radio(form, &options, COMPARISONS.len())
}

pub(super) fn value_section(form: &mut Form, title: Option<&str>, range: (i32, i32), same_holder: bool, source: (usize, usize)) -> (ControlId, Block) {
    let value = ValueOrVariable::new(range.0, range.1, PickFilter::Any).with_targets(Vec::new(), same_holder).with_source(source);
    let id = form.add(Control::Value(Box::new(value)));
    let block = match title {
        Some(t) => section(p(t), Block::Control(id)),
        None => Block::Control(id),
    };
    (id, block)
}

fn selected(form: &mut Form, id: ControlId) -> Option<WiredVariable> {
    form.variable_mut(id).and_then(VariablePicker::selected)
}

pub(super) fn picked_id(form: &Form, id: ControlId) -> String {
    form.variable(id).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)
}

pub(super) fn value_id(form: &Form, id: ControlId) -> String {
    form.value(id).map_or_else(|| NO_VARIABLE_ID.to_string(), ValueOrVariable::selected_id)
}

pub(super) fn value_of(form: &Form, id: ControlId) -> (i32, i32, i32, bool) {
    form.value(id).map_or((OPTION_LITERAL, 0, 0, false), |v| (v.option(), v.number_value(), v.target(), v.reference_on_target()))
}

pub(super) fn finalize_picker(form: &mut Form, id: ControlId, history: &mut History) {
    if let Some(p) = form.variable_mut(id) {
        p.finalize(history);
    }
}

pub(super) fn finalize_value(form: &mut Form, id: ControlId, history: &mut History) {
    if let Some(v) = form.value_mut(id) {
        v.finalize_selection(history);
    }
}

pub(super) fn init_value(def: &Def, form: &mut Form, id: ControlId, custom: &[i32], init: Init) {
    let configured = sources::merged_options(custom, def.context.context_visible, sources::FURNI);
    if let Some(v) = form.value_mut(id) {
        v.set_configured(configured);
        v.init_with(def.variables(), init);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedPicker {
    picker: ControlId,
    sources: ControlId,
    custom: &'static [i32],
    filter: PickFilter,
}

impl TargetedPicker {
    fn build_with(form: &mut Form, filter: PickFilter, custom: &'static [i32], title: Caption, extra: Option<ControlId>) -> (Self, Block) {
        let picker = picker(form);
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let child = match extra {
            Some(e) => Block::List(List::vertical(vec![Block::Control(picker), Block::Control(e)])),
            None => Block::Control(picker),
        };
        let Block::Section(mut s) = section(title, child) else { unreachable!() };
        s.right.push(HeaderOption::SourceType(sources));
        (Self { picker, sources, custom, filter }, Block::Section(s))
    }

    fn build(form: &mut Form, filter: PickFilter, custom: &'static [i32]) -> Self {
        let (picker, block) = Self::build_with(form, filter, custom, Caption::key(VARIABLE_SELECTION), None);
        form.blocks.push(block);
        picker
    }

    fn edit_start(&self, def: &Def, form: &mut Form, target: i32, variable: &str) {
        let options = sources::merged_options(self.custom, def.context.context_visible, target);
        self.edit_with(def, form, target, variable, options);
    }

    fn edit_with(&self, def: &Def, form: &mut Form, target: i32, variable: &str, options: Vec<i32>) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), self.filter.clone(), variable, target);
        }
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(options, target);
        }
    }

    fn target(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(sources::FURNI, |t| t.selected)
    }

    fn changed(&self, form: &mut Form, control: ControlId) -> bool {
        if control != self.sources {
            return false;
        }
        let target = self.target(form);
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(target);
        }
        true
    }

    fn variable_id(&self, form: &Form) -> String {
        picked_id(form, self.picker)
    }

    fn finalize(&self, form: &mut Form, history: &mut History) {
        finalize_picker(form, self.picker, history);
    }
}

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

pub(super) const NO_OPERAND: [i32; 3] = [103, 60, 110];

pub(super) fn operations() -> Vec<DropdownOption> {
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
        let (selection, block) = TargetedPicker::build_with(form, filter, &CONTEXT_ONLY, p("variables.variable_selection"), Some(overwrite));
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
                let init = Init { variable_id: reference, target: def.int(4), option: mode - 1, literal, primary: Some(w.source), same_holder };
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
        let reference = v.as_ref().is_some_and(|v| v.variable_type == VARIABLE_TYPE_REFERENCE || v.availability == AVAILABILITY_REFERENCE_SHARED);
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
            super::super::super::form::collapsible(p("variables.trigger_options"), Block::Control(options), options_open),
            super::super::super::form::collapsible(p("variables.trigger_origin"), Block::Control(origins), origins_open),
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
