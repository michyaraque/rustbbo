use super::super::{Def, Logic, Request, p, radio_value, set_radio};
use super::names::{PlaceholderName, PlaceholderType};
use super::{display_mode, flat_name, picker, text_mode_allowed};
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, section};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariablePlaceholder {
    name: PlaceholderName,
    picker: ControlId,
    sources: ControlId,
    mode: ControlId,
    kind: PlaceholderType,
    latest: Option<String>,
}

impl VariablePlaceholder {
    fn target(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(0, |t| t.selected)
    }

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

    fn refresh_multiple(&self, form: &mut Form) {
        let single = matches!(self.target(form), t if t == crate::modules::game_wired::sources::CONTEXT || t == crate::modules::game_wired::sources::GLOBAL);
        if let Some(r) = form.radio_mut(self.kind.options) {
            if let Some(item) = r.items.iter_mut().find(|i| i.id == 1) {
                item.disabled = single;
            }
            if single {
                r.select(0);
            }
        }
    }
}

impl Logic for VariablePlaceholder {
    fn build(form: &mut Form) -> Self {
        let name = PlaceholderName::build(form, p("texts.placeholder_name"), "$");
        let picker = picker(form);
        let sources = form.add(Control::SourceType(crate::modules::game_wired::sources::SourceTypes::default()));
        let Block::Section(mut s) = section(p("variables.variable_selection"), Block::Control(picker)) else { unreachable!() };
        s.right.push(crate::modules::game_wired::form::HeaderOption::SourceType(sources));
        form.blocks.push(Block::Section(s));
        let mode = display_mode(form, "texts.variable_display_type");
        let kind = PlaceholderType::build(form, None);
        Self { name, picker, sources, mode, kind, latest: None }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mut parts = def.string().split('\t');
        let name = parts.next().unwrap_or_default().to_string();
        let delimiter = parts.next().unwrap_or_default().to_string();
        set_radio(form, self.mode, i32::from(def.flag(2)));
        self.name.set(form, &name);
        set_radio(form, self.kind.options, i32::from(def.flag(0)));
        if let Some(t) = form.input_mut(self.kind.delimiter) {
            t.set(&delimiter);
        }
        let target = def.int(1);
        let variable = def.def.variable_ids.first().map_or("", String::as_str);
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::HasValue, variable, target);
        }
        let options = crate::modules::game_wired::sources::merged_options(
            &[crate::modules::game_wired::sources::GLOBAL, crate::modules::game_wired::sources::CONTEXT],
            def.context.context_visible,
            target,
        );
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(options, target);
        }
        self.latest = form.variable_mut(self.picker).and_then(VariablePicker::selected).map(|v| flat_name(&v.name));
        self.variable_changed(form);
        self.refresh_multiple(form);
    }

    fn merged_type(&self, form: &Form, _id: usize) -> i32 {
        self.target(form)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(self.kind.multiple(form)), self.target(form), radio_value(form, self.mode)]
    }

    fn string_param(&self, form: &Form) -> String {
        let name = self.name.name(form);
        if self.kind.multiple(form) { format!("{name}\t{}", self.kind.delimiter(form)) } else { name }
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![form.variable(self.picker).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.name.input {
            self.name.refresh(form);
        } else if control == self.sources {
            let target = self.target(form);
            if let Some(p) = form.variable_mut(self.picker) {
                let _ = p.set_target(target);
            }
            self.refresh_multiple(form);
            self.variable_changed(form);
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
