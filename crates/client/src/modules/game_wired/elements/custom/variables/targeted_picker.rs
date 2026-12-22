use super::super::Def;
use super::{VARIABLE_SELECTION, finalize_picker, picked_id, picker};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, HeaderOption, List, section};
use crate::modules::game_wired::sources::{self, SourceTypes};
use crate::modules::game_wired::varpick::{History, PickFilter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedPicker {
    pub(super) picker: ControlId,
    pub(super) sources: ControlId,
    custom: &'static [i32],
    filter: PickFilter,
}

impl TargetedPicker {
    pub(super) fn build_with(form: &mut Form, filter: PickFilter, custom: &'static [i32], title: Caption, extra: Option<ControlId>) -> (Self, Block) {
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

    pub(super) fn build(form: &mut Form, filter: PickFilter, custom: &'static [i32]) -> Self {
        let (picker, block) = Self::build_with(form, filter, custom, Caption::key(VARIABLE_SELECTION), None);
        form.blocks.push(block);
        picker
    }

    pub(super) fn edit_start(&self, def: &Def, form: &mut Form, target: i32, variable: &str) {
        let options = sources::merged_options(self.custom, def.context.context_visible, target);
        self.edit_with(def, form, target, variable, options);
    }

    pub(super) fn edit_with(&self, def: &Def, form: &mut Form, target: i32, variable: &str, options: Vec<i32>) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), self.filter.clone(), variable, target);
        }
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(options, target);
        }
    }

    pub(super) fn target(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(sources::FURNI, |t| t.selected)
    }

    pub(super) fn changed(&self, form: &mut Form, control: ControlId) -> bool {
        if control != self.sources {
            return false;
        }
        let target = self.target(form);
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(target);
        }
        true
    }

    pub(super) fn variable_id(&self, form: &Form) -> String {
        picked_id(form, self.picker)
    }

    pub(super) fn finalize(&self, form: &mut Form, history: &mut History) {
        finalize_picker(form, self.picker, history);
    }
}
