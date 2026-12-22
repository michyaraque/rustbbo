use proto::messages::WiredVariable;
use ui::layout::Node;

use super::super::{Def, dropdown, dropdown_value, set_dropdown};
use crate::modules::game_wired::form::{
    AssetButton, Block, Caption, Control, ControlId, DetachedId, Form, HeaderOption, List, keyed, section,
};
use crate::modules::game_wired::input_sources::{MergedSource, SourceBase, SourceControl, has_advanced_sources};
use crate::modules::game_wired::sources::{self, SourceTypes};
use crate::modules::game_wired::value::{OPTION_LITERAL, ValueOrVariable};
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

pub(super) const CONDITION_PARAMS: usize = 7;
const CONDITION_WIDTH: i32 = 250;
const MODE_EXISTS: i32 = 0;
const MODE_ABSENT: i32 = 1;
const MODE_MATCHES: i32 = 2;
const COMPARISON_EQUAL: i32 = 1;
const COMPARISONS: [(i32, &str); 6] = [(0, "<"), (3, "<="), (1, "="), (4, "!="), (5, ">="), (2, ">")];
const INVALID_PREDICATE: &str = "wiredfurni.error.context_menu.invalid_predicate";
const EDIT: &str = "wiredfurni.predicate.edit";

pub(super) fn targets_for(kind: i32) -> Vec<i32> {
    if kind == sources::USERS { vec![sources::GLOBAL, sources::USERS] } else { vec![sources::GLOBAL, sources::FURNI, sources::USERS] }
}

fn accepts(v: &WiredVariable) -> bool {
    !v.requires_execution_context
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Condition {
    claimed: usize,
    pub(super) frame: DetachedId,
    pub(super) summary: ControlId,
    pub(super) remove: ControlId,
    pub(super) sources: ControlId,
    pub(super) picker: ControlId,
    pub(super) mode: ControlId,
    pub(super) comparison: ControlId,
    pub(super) value: ControlId,
    pub(super) ok: ControlId,
    pub(super) source: ControlId,
    attached: bool,
    pub(super) enabled: bool,
    pub(super) target: i32,
    pub(super) targets: Vec<i32>,
}

impl Condition {
    pub(super) fn build(form: &mut Form, claimed: usize, title: &str) -> (Self, Block) {
        let summary = form.add(Control::Button(Caption::key(EDIT)));
        let remove = form.add(Control::Asset(AssetButton { asset: "input_remove", tooltip: "wiredfurni.context_menu.conditions.remove" }));
        let row = Block::List(List::row(vec![Block::Control(summary), Block::Control(remove)]).keyed(summary));
        let picker = form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())));
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let modes = [(MODE_EXISTS, "exists"), (MODE_ABSENT, "absent"), (MODE_MATCHES, "matches")];
        let mode = dropdown(form, modes.iter().map(|&(id, k)| (id, Caption::key(format!("wiredfurni.predicate.{k}")))).collect());
        let comparison = dropdown(form, COMPARISONS.iter().map(|&(id, c)| (id, Caption::Raw(c.into()))).collect());
        let targets = targets_for(sources::FURNI);
        let value = ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::NoExecutionContext)
            .with_targets(targets.clone(), false)
            .with_source((claimed + 1, claimed + 1));
        let value = form.add(Control::Value(Box::new(value)));
        let ok = form.add(Control::Button(Caption::key("generic.ok")));
        let source = form.add(Control::Source(Box::new(SourceControl {
            base: SourceBase::Merged,
            id: claimed,
            source: MergedSource::new(claimed, claimed),
            selector: None,
            disabled: false,
        })));
        let Block::Section(mut choose) = section(
            Caption::key("wiredfurni.predicate.variable"),
            Block::List(List::vertical(vec![
                Block::Control(picker),
                Block::Control(source),
                Block::Control(mode),
                Block::Control(comparison),
            ])),
        ) else {
            unreachable!()
        };
        choose.right.push(HeaderOption::SourceType(sources));
        let padded = Block::List(List::vertical(vec![Block::Spacer, Block::Section(choose)]).spaced(form.metrics().section_spacing));
        let value_block = keyed(section(Caption::key("wiredfurni.predicate.value"), Block::Control(value)), value);
        let frame = form.detach(Caption::key(title), CONDITION_WIDTH, vec![padded, value_block, Block::Control(ok)]);
        let condition = Self {
            claimed,
            frame,
            summary,
            remove,
            sources,
            picker,
            mode,
            comparison,
            value,
            ok,
            source,
            attached: false,
            enabled: false,
            target: sources::USERS,
            targets,
        };
        (condition, row)
    }

    pub(super) fn init(&mut self, def: &Def, form: &mut Form, at: usize) {
        form.show_detached(self.frame, false);
        self.attached = has_advanced_sources(def.def);
        self.enabled = def.int(at) != 0;
        set_dropdown(form, self.mode, def.int(at + 1));
        self.target = def.int(at + 2);
        set_dropdown(form, self.comparison, def.int(at + 3));
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::NoExecutionContext, def.variable(self.claimed), self.target);
        }
        let targets = self.targets.clone();
        if let Some(v) = form.value_mut(self.value) {
            v.set_configured(targets);
            v.init(def.variables(), def.variable(self.claimed + 1), def.int(at + 6), def.int(at + 4), def.int(at + 5));
        }
        self.sync_selector(form);
        self.mode_changed(form, def.variables());
    }

    pub(super) fn reset(&mut self, form: &mut Form, variables: &[WiredVariable]) {
        form.show_detached(self.frame, false);
        self.enabled = false;
        set_dropdown(form, self.mode, MODE_EXISTS);
        set_dropdown(form, self.comparison, COMPARISON_EQUAL);
        self.target = if self.targets.contains(&sources::USERS) { sources::USERS } else { self.targets[0] };
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(variables, PickFilter::NoExecutionContext, "", self.target);
        }
        if let Some(v) = form.value_mut(self.value) {
            v.init(variables, "", sources::GLOBAL, OPTION_LITERAL, 0);
        }
        self.sync_selector(form);
        self.mode_changed(form, variables);
    }

    pub(super) fn retarget(&mut self, form: &mut Form, targets: &[i32]) {
        self.targets = targets.to_vec();
        if !self.targets.contains(&self.target) {
            self.target = self.targets[0];
        }
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(self.target);
        }
        self.sync_selector(form);
        if let Some(v) = form.value_mut(self.value) {
            let target = v.target();
            v.set_configured(targets.to_vec());
            v.set_target(target);
        }
    }

    fn sync_selector(&self, form: &mut Form) {
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(self.targets.clone(), self.target);
        }
        form.set_visible(self.source, self.target >= 0);
    }

    pub(super) fn matches(&self, form: &Form) -> bool {
        dropdown_value(form, self.mode) == MODE_MATCHES
    }

    pub(super) fn mode_changed(&self, form: &mut Form, variables: &[WiredVariable]) {
        let matches = self.matches(form);
        form.set_visible(self.comparison, matches);
        form.set_visible(self.value, matches);
        self.summarize(form, variables);
    }

    fn selected<'a>(&self, form: &Form, variables: &'a [WiredVariable]) -> Option<&'a WiredVariable> {
        let id = form.variable(self.picker)?.selected_id();
        variables.iter().find(|v| v.id == id)
    }

    pub(super) fn summarize(&self, form: &mut Form, variables: &[WiredVariable]) {
        let caption = match self.selected(form, variables) {
            None => Caption::key(EDIT),
            Some(variable) => {
                let mode = dropdown_value(form, self.mode);
                let tail = if mode == MODE_MATCHES {
                    let operand = match form.value(self.value) {
                        Some(v) if v.option() == OPTION_LITERAL => v.number_value().to_string(),
                        Some(v) => {
                            let id = v.selected_id();
                            variables.iter().find(|x| x.id == id).map_or_else(|| "?".to_string(), |x| x.name.clone())
                        }
                        None => "?".to_string(),
                    };
                    let comparison = COMPARISONS.iter().find(|(id, _)| *id == dropdown_value(form, self.comparison)).map_or("", |(_, c)| c);
                    Caption::Raw(format!("{comparison} {operand}"))
                } else {
                    let key = if mode == MODE_EXISTS { "exists" } else { "absent" };
                    Caption::key(format!("wiredfurni.predicate.{key}"))
                };
                Caption::Joined(vec![Caption::Raw(variable.name.clone()), tail])
            }
        };
        if let Some(Control::Button(c)) = form.control_mut(self.summary) {
            *c = caption;
        }
    }

    pub(super) fn open(&self, form: &mut Form) {
        if self.attached {
            form.show_detached(self.frame, true);
        }
    }

    pub(super) fn close(&self, form: &mut Form, variables: &[WiredVariable]) {
        form.show_detached(self.frame, false);
        self.summarize(form, variables);
    }

    pub(super) fn int_params(&self, form: &Form) -> [i32; CONDITION_PARAMS] {
        let value = form.value(self.value);
        [
            i32::from(self.enabled),
            dropdown_value(form, self.mode),
            self.target,
            dropdown_value(form, self.comparison),
            value.map_or(OPTION_LITERAL, ValueOrVariable::option),
            value.map_or(0, ValueOrVariable::number_value),
            value_target(form, self),
        ]
    }

    pub(super) fn variable_ids(&self, form: &Form) -> [String; 2] {
        let picked = form
            .variable(self.picker)
            .map_or_else(|| crate::modules::game_wired::variables::NO_VARIABLE_ID.to_string(), VariablePicker::selected_id);
        let value = form
            .value(self.value)
            .map_or_else(|| crate::modules::game_wired::variables::NO_VARIABLE_ID.to_string(), ValueOrVariable::selected_id);
        [picked, value]
    }

    pub(super) fn validation_error(&self, form: &Form, variables: &[WiredVariable]) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let matches = self.matches(form);
        match self.selected(form, variables) {
            Some(v) if accepts(v) && (!matches || v.has_value) => {}
            _ => return Some(INVALID_PREDICATE.into()),
        }
        if !matches {
            return None;
        }
        form.value(self.value).and_then(ValueOrVariable::error).map(|e| e.key().0.to_string())
    }

    pub(super) fn finalize(&self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
        if let Some(v) = form.value_mut(self.value) {
            v.finalize_selection(history);
        }
    }
}

pub(super) fn value_target(form: &Form, condition: &Condition) -> i32 {
    form.value(condition.value).map_or(sources::GLOBAL, ValueOrVariable::target)
}
