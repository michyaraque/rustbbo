use super::super::{Def, Logic, Request, p, radio, radio_value, set_radio, usage_info};
use super::names::PlaceholderName;
use super::{display_mode, flat_name, picker, text_mode_allowed};
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, collapsible, section};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableCapturer {
    name: PlaceholderName,
    picker: ControlId,
    mode: ControlId,
    latest: Option<String>,
}

impl VariableCapturer {
    fn variable_changed(&mut self, form: &mut Form) {
        let selected = form.variable_mut(self.picker).and_then(VariablePicker::selected);
        text_mode_allowed(form, self.mode, selected.as_ref());
        let current = self.name.name(form);
        if current.is_empty() || self.latest.as_ref().is_some_and(|l| *l == current) {
            let pretty = selected.as_ref().map(|v| flat_name(&v.name)).unwrap_or_default();
            self.name.set(form, &pretty);
        }
        self.latest = selected.map(|v| flat_name(&v.name));
    }
}

impl Logic for VariableCapturer {
    fn build(form: &mut Form) -> Self {
        let name = PlaceholderName::build(form, p("texts.capturer_name"), "#");
        let picker = picker(form);
        form.blocks.push(section(p("variables.variable_selection"), Block::Control(picker)));
        let mode = display_mode(form, "texts.variable_input_type");
        Self { name, picker, mode, latest: None }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.mode, i32::from(def.flag(0)));
        let name = def.string().split('\t').next().unwrap_or_default().to_string();
        self.name.set(form, &name);
        let variable = def.def.variable_ids.first().map_or("", String::as_str);
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::Capturable, variable, crate::modules::game_wired::sources::CONTEXT);
        }
        self.latest = form.variable_mut(self.picker).and_then(VariablePicker::selected).map(|v| flat_name(&v.name));
        self.variable_changed(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.mode)]
    }

    fn string_param(&self, form: &Form) -> String {
        self.name.name(form)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![form.variable(self.picker).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.name.input {
            self.name.refresh(form);
        } else if control == self.picker {
            self.variable_changed(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChestItemTypeScanner {
    picker: ControlId,
    mode: ControlId,
}

impl Logic for ChestItemTypeScanner {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.chest_item_type_scanner.info"));
        let picker = picker(form);
        form.blocks.push(section(p("variables.variable_selection"), Block::Control(picker)));
        let mode = radio(form, &[(0, p("chest_item_type_scanner.0")), (1, p("chest_item_type_scanner.1"))], 1);
        let open = form.add(Control::Expand(false));
        form.blocks.push(collapsible(p("chest_item_type_scanner"), Block::Control(mode), open));
        Self { picker, mode }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let variable = def.def.variable_ids.first().map_or("", String::as_str);
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::Capturable, variable, crate::modules::game_wired::sources::CONTEXT);
        }
        set_radio(form, self.mode, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.mode)]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![form.variable(self.picker).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)]
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
    }
}
