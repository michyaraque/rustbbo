use proto::messages::WiredVariable;

use super::super::super::super::controls::NumberInput;
use super::super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Text, TextWidth, collapsible, section};
use super::super::super::super::sources::{GLOBAL, SourceTypes};
use super::super::variables::{finalize_picker, picked_id, picker};
use super::super::{checked, number, number_value, p, set_checked, set_number};
use super::state::{Bound, EditorState};
use crate::modules::game_wired::varpick::{History, PickFilter};

const FLEXIBLE: i32 = -1;
const DEFAULT_RANGE: (i32, i32) = (0, 100);
const MIN_LABEL_WIDTH: i32 = 26;
const SEPARATOR_WIDTH: i32 = 8;
const MAX_LABEL_WIDTH: i32 = 30;
const ENABLED: i32 = 0;

pub fn whole_number(initial: i32) -> NumberInput {
    NumberInput::new(initial, i32::MIN, i32::MAX, FLEXIBLE, 0, false)
}

fn label(text: &str, width: i32) -> Block {
    Block::Text(Text { width: TextWidth::Exact(width), ..Text::stretch(Caption::Raw(text.into())) })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueRange {
    min: ControlId,
    max: ControlId,
}

impl ValueRange {
    pub fn build(form: &mut Form) -> Self {
        let min = number(form, whole_number(DEFAULT_RANGE.0));
        let max = number(form, whole_number(DEFAULT_RANGE.1));
        let info = Text::multiline(p("variablefx.value_range.info")).colored(form.metrics().soft_text_color);
        let row = List::row(vec![
            label("Min:", MIN_LABEL_WIDTH),
            Block::Control(min),
            label("-", SEPARATOR_WIDTH),
            label("Max:", MAX_LABEL_WIDTH),
            Block::Control(max),
        ]);
        form.blocks.push(section(p("variablefx.value_range"), Block::List(List::vertical(vec![Block::Text(info), Block::List(row)]))));
        Self { min, max }
    }

    pub fn owns(&self, control: ControlId) -> bool {
        control == self.min || control == self.max
    }

    pub fn show(&self, form: &mut Form, state: &EditorState) {
        set_number(form, self.min, state.min);
        set_number(form, self.max, state.max);
    }

    pub fn apply(&self, form: &Form, state: &mut EditorState) {
        state.min = number_value(form, self.min);
        state.max = number_value(form, self.max);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverrideRow {
    enabled: ControlId,
    picker: ControlId,
    sources: ControlId,
}

impl OverrideRow {
    fn build(form: &mut Form, caption: Caption) -> Self {
        let picker = picker(form);
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let row = List::row(vec![Block::Control(picker), Block::Control(sources)]);
        let enabled = form.add(Control::Checks(Checks::new(vec![(ENABLED, caption)]).with_under(ENABLED, Block::List(row))));
        Self { enabled, picker, sources }
    }

    fn owns(&self, control: ControlId) -> bool {
        [self.enabled, self.picker, self.sources].contains(&control)
    }

    fn show(&self, form: &mut Form, bound: &Bound, source: i32, variables: &[WiredVariable]) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(variables, PickFilter::Valued(Box::new(PickFilter::NoExecutionContext)), &bound.variable, bound.target);
        }
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![source, GLOBAL], bound.target);
        }
        set_checked(form, self.enabled, ENABLED, bound.enabled);
    }

    fn retarget(&self, form: &mut Form, control: ControlId) {
        if control != self.sources {
            return;
        }
        let Some(target) = form.source_types(self.sources).map(|t| t.selected) else { return };
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(target);
        }
    }

    fn apply(&self, form: &Form, bound: &mut Bound) {
        bound.enabled = checked(form, self.enabled, ENABLED);
        bound.target = form.source_types(self.sources).map_or(bound.target, |t| t.selected);
        bound.variable = picked_id(form, self.picker);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancedRange {
    min: OverrideRow,
    max: OverrideRow,
}

impl AdvancedRange {
    pub fn build(form: &mut Form) -> Self {
        let min = OverrideRow::build(form, p("variablefx.advanced.override_min"));
        let max = OverrideRow::build(form, p("variablefx.advanced.override_max"));
        let rows =
            List::vertical(vec![Block::Control(min.enabled), Block::Control(max.enabled)]).spaced(form.metrics().generic_vertical_spacing);
        let open = form.add(Control::Expand(false));
        form.blocks.push(collapsible(p("variablefx.advanced.range"), Block::List(rows), open));
        Self { min, max }
    }

    pub fn owns(&self, control: ControlId) -> bool {
        self.min.owns(control) || self.max.owns(control)
    }

    pub fn show(&self, form: &mut Form, state: &EditorState, variables: &[WiredVariable]) {
        self.min.show(form, &state.override_min, state.source, variables);
        self.max.show(form, &state.override_max, state.source, variables);
    }

    pub fn retarget(&self, form: &mut Form, control: ControlId) {
        self.min.retarget(form, control);
        self.max.retarget(form, control);
    }

    pub fn apply(&self, form: &Form, state: &mut EditorState) {
        self.min.apply(form, &mut state.override_min);
        self.max.apply(form, &mut state.override_max);
    }

    pub fn finalize(&self, form: &mut Form, history: &mut History) {
        finalize_picker(form, self.min.picker, history);
        finalize_picker(form, self.max.picker, history);
    }
}
