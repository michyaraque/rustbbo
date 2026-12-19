use ui::layout::Node;

use super::super::super::form::{Block, Caption, Control, ControlId, Form, HeaderOption, section};
use super::super::super::sources::{self, SourceTypes};
use super::{Def, Logic, Request};
use crate::wired_varpick::{History, PickFilter, VariablePicker};

const VARIABLE_SELECTION: &str = "wiredfurni.params.variables.variable_selection";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedPicker {
    picker: ControlId,
    sources: ControlId,
    custom: &'static [i32],
    filter: PickFilter,
}

impl TargetedPicker {
    fn build(form: &mut Form, filter: PickFilter, custom: &'static [i32]) -> Self {
        let picker = form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())));
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let Block::Section(mut s) = section(Caption::key(VARIABLE_SELECTION), Block::Control(picker)) else { unreachable!() };
        s.right.push(HeaderOption::SourceType(sources));
        form.blocks.push(Block::Section(s));
        Self { picker, sources, custom, filter }
    }

    fn edit_start(&self, def: &Def, form: &mut Form, target: i32, variable: &str) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), self.filter.clone(), variable, target);
        }
        let options = sources::merged_options(self.custom, def.context.context_visible, target);
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(options, target);
        }
    }

    fn target(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(sources::FURNI, |t| t.selected)
    }

    fn changed(&self, form: &mut Form, control: ControlId) {
        if control != self.sources {
            return;
        }
        let target = self.target(form);
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(target);
        }
    }

    fn variable_id(&self, form: &Form) -> String {
        form.variable(self.picker).map_or_else(|| crate::wired_variables::NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)
    }

    fn finalize(&self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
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
                Self { selection: TargetedPicker::build(form, $filter, &[sources::CONTEXT]) }
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.selection.edit_start(def, form, def.int(0), def.variable(0));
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
