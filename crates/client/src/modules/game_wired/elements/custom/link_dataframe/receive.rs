use proto::messages::WiredVariable;
use ui::layout::Node;

use super::super::{Def, Logic, Request, dropdown, p, set_text, text};
use super::codec::{self, INVALID_DATAFRAME, MAX_ROWS};
use super::{DUPLICATED_KEY, Rows, choose, label, row_problem, row_section, short_input};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, List};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const PLACEHOLDER: i32 = 0;
const VARIABLE: i32 = 1;
const PARAMS: usize = 1 + MAX_ROWS;
const LABELS: [&str; 3] = ["key", "placeholder", "capture_variable"];
const INVALID_VARIABLE: &str = "wiredfurni.error.link.invalid_capture_variable";
const DESTINATION_CONFLICT: &str = "wiredfurni.error.link.destination_conflict";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    key: ControlId,
    kind: ControlId,
    placeholder: ControlId,
    picker: ControlId,
    variable: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Placeholder(String),
    Variable(String),
}

impl Row {
    fn build(form: &mut Form, index: usize) -> (Self, Block) {
        let key = short_input(form);
        let kind = dropdown(form, vec![(PLACEHOLDER, p("link.destination.placeholder")), (VARIABLE, p("link.destination.variable"))]);
        let placeholder = short_input(form);
        let picker = VariablePicker::new(&Node::default(), 0).with_illumina_style().sized_like_input();
        let picker = form.add(Control::Variable(Box::new(picker)));
        let first = List::line(vec![label(form, "key", LABELS), Block::Control(key), Block::Control(kind)]);
        let second = List::line(vec![label(form, "placeholder", LABELS), Block::Control(placeholder)]).keyed(placeholder);
        let third = List::line(vec![label(form, "capture_variable", LABELS), Block::Control(picker)]).keyed(picker);
        let block = row_section(index, vec![Block::List(first), Block::List(second), Block::List(third)]);
        (Self { key, kind, placeholder, picker, variable: NO_VARIABLE_ID.to_string() }, block)
    }

    fn init(&mut self, def: &Def, form: &mut Form, index: usize, (key, placeholder): &codec::Row) {
        set_text(form, self.key, key);
        set_text(form, self.placeholder, placeholder);
        self.variable = def.variable(index).to_string();
        choose(form, self.kind, def.int(index + 1));
        if let Some(picker) = form.variable_mut(self.picker) {
            picker.init(def.variables(), PickFilter::LinkCapture, def.variable(index), sources::CONTEXT);
        }
        self.sync(form);
    }

    fn kind(&self, form: &Form) -> i32 {
        form.dropdown(self.kind).map_or(-1, |d| d.selected)
    }

    fn sync(&self, form: &mut Form) {
        let kind = self.kind(form);
        form.set_visible(self.placeholder, kind == PLACEHOLDER);
        form.set_visible(self.picker, kind == VARIABLE);
    }

    fn picked<'a>(&self, form: &'a Form) -> Option<&'a WiredVariable> {
        form.variable(self.picker).and_then(VariablePicker::chosen)
    }

    fn kind_changed(&mut self, form: &mut Form) {
        if let Some(picked) = self.picked(form) {
            self.variable = picked.id.clone();
        }
        self.sync(form);
    }

    fn placeholder(&self, form: &Form) -> String {
        if self.kind(form) == PLACEHOLDER { text(form, self.placeholder).to_lowercase() } else { String::new() }
    }

    fn entry(&self, form: &Form) -> codec::Row {
        (codec::normalize_key(&text(form, self.key)), self.placeholder(form))
    }

    fn variable_id(&self, form: &Form) -> String {
        match self.picked(form) {
            Some(picked) if self.kind(form) == VARIABLE => picked.id.clone(),
            _ => self.variable.clone(),
        }
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if self.kind(form) == VARIABLE
            && let Some(picker) = form.variable_mut(self.picker)
        {
            picker.finalize(history);
            self.variable = picker.selected_id();
        }
    }

    fn problem(&self, form: &Form) -> Option<&'static str> {
        let error = codec::key_error(&text(form, self.key));
        error.or_else(|| match self.kind(form) {
            PLACEHOLDER => codec::placeholder_error(&self.placeholder(form)),
            VARIABLE => {
                let valid = self.picked(form).is_some_and(|v| PickFilter::LinkCapture.accepts(v));
                (!valid).then_some(INVALID_VARIABLE)
            }
            _ => Some(INVALID_DATAFRAME),
        })
    }

    fn destination(&self, form: &Form) -> Destination {
        if self.kind(form) == PLACEHOLDER {
            Destination::Placeholder(self.placeholder(form))
        } else {
            Destination::Variable(self.variable_id(form))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveLinkDataframe {
    rows: Rows,
    entries: Vec<Row>,
}

impl ReceiveLinkDataframe {
    fn shown(&self) -> &[Row] {
        &self.entries[..self.rows.count]
    }
}

impl Logic for ReceiveLinkDataframe {
    fn build(form: &mut Form) -> Self {
        let (entries, blocks): (Vec<Row>, Vec<Block>) = (0..MAX_ROWS).map(|i| Row::build(form, i)).unzip();
        let keys = entries.iter().map(|e| e.key).zip(blocks).collect();
        let rows = Rows::build(form, keys);
        for entry in &entries {
            entry.sync(form);
        }
        Self { rows, entries }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let loaded = self.rows.load(def, form, PARAMS);
        if self.rows.invalid {
            return;
        }
        for (i, (entry, row)) in self.entries.iter_mut().zip(&loaded).enumerate() {
            entry.init(def, form, i, row);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        std::iter::once(self.rows.count as i32).chain(self.entries.iter().map(|e| e.kind(form))).collect()
    }

    fn string_param(&self, form: &Form) -> String {
        codec::encode(&self.shown().iter().map(|e| e.entry(form)).collect::<Vec<_>>())
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        self.entries.iter().map(|e| e.variable_id(form)).collect()
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.rows.selector {
            self.rows.picked(form);
        } else if let Some(entry) = self.entries.iter_mut().find(|e| e.kind == control) {
            entry.kind_changed(form);
        }
        Request::None
    }

    fn form_problem(&self, form: &Form) -> Option<Caption> {
        if self.rows.invalid {
            return Some(Caption::key(INVALID_DATAFRAME));
        }
        let mut keys = Vec::with_capacity(self.rows.count);
        let mut destinations = Vec::with_capacity(self.rows.count);
        for (i, entry) in self.shown().iter().enumerate() {
            if let Some(error) = entry.problem(form) {
                return Some(row_problem(i, Caption::key(error)));
            }
            let key = codec::normalize_key(&text(form, entry.key));
            if keys.contains(&key) {
                return Some(Caption::key(DUPLICATED_KEY));
            }
            keys.push(key);
            let destination = entry.destination(form);
            if destinations.contains(&destination) {
                return Some(Caption::key(DESTINATION_CONFLICT));
            }
            destinations.push(destination);
        }
        codec::storage_error(&self.string_param(form), &self.int_params(form), &self.variable_ids(form)).map(Caption::key)
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        for entry in &mut self.entries[..self.rows.count] {
            entry.finalize(form, history);
        }
    }
}
