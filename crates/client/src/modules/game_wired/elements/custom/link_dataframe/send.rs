use proto::messages::WiredVariable;

use super::super::variables::{GLOBAL_AND_CONTEXT, init_value, value_section};
use super::super::{Def, Logic, Request, dropdown, input, p, set_text, text};
use super::codec::{self, INVALID_DATAFRAME, MAX_ROWS};
use super::{DUPLICATED_KEY, Rows, choose, label, row_problem, row_section, short_input};
use crate::modules::game_wired::form::{Block, Caption, ControlId, Form, List};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::{Accepts, Init, OPTION_LITERAL, OPTION_VARIABLE, ValueOrVariable};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter};

const NUMBER_LITERAL: i32 = 0;
const NUMBER_VARIABLE: i32 = 1;
const VARIABLE_TEXT: i32 = 2;
const CUSTOM_MESSAGE: i32 = 3;
const ROW_PARAMS: usize = 3;
const PARAMS: usize = 1 + MAX_ROWS * ROW_PARAMS;
const LABELS: [&str; 3] = ["key", "value", "message"];
const TOO_MUCH_TEXT: &str = "wiredfurni.error.too_much_text";
const SELECT_SOURCE_VARIABLE: &str = "wiredfurni.params.link.select_source_variable";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    key: ControlId,
    kind: ControlId,
    value: ControlId,
    message: ControlId,
    variable: String,
}

impl Row {
    fn build(form: &mut Form, index: usize) -> (Self, Block) {
        let key = short_input(form);
        let kinds = vec![
            (NUMBER_LITERAL, p("link.source.number")),
            (VARIABLE_TEXT, p("link.source.variable_text")),
            (CUSTOM_MESSAGE, p("link.source.message")),
        ];
        let kind = dropdown(form, kinds);
        let (value, value_block) = value_section(form, None, (i32::MIN, i32::MAX), false, (index + 1, index));
        let message = input(form, codec::MAX_MESSAGE_BYTES, None);
        let first = List::line(vec![label(form, "key", LABELS), Block::Control(key), Block::Control(kind)]);
        let second = List::line(vec![label(form, "value", LABELS), value_block]).keyed(value);
        let third = List::line(vec![label(form, "message", LABELS), Block::Control(message)]).keyed(message);
        let block = row_section(index, vec![Block::List(first), Block::List(second), Block::List(third)]);
        (Self { key, kind, value, message, variable: NO_VARIABLE_ID.to_string() }, block)
    }

    fn init(&mut self, def: &Def, form: &mut Form, index: usize, (key, message): &codec::Row) {
        let at = 1 + index * ROW_PARAMS;
        let mode = def.int(at);
        set_text(form, self.key, key);
        self.variable = def.variable(index).to_string();
        choose(form, self.kind, if mode == NUMBER_VARIABLE { NUMBER_LITERAL } else { mode });
        let option = if mode == NUMBER_VARIABLE || mode == VARIABLE_TEXT { OPTION_VARIABLE } else { OPTION_LITERAL };
        self.sync(form);
        let init = Init {
            variable_id: def.variable(index),
            target: def.int(at + 2),
            option,
            literal: def.int(at + 1),
            primary: None,
            same_holder: false,
        };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
        set_text(form, self.message, message);
    }

    fn picked_kind(&self, form: &Form) -> i32 {
        form.dropdown(self.kind).map_or(-1, |d| d.selected)
    }

    fn mode(&self, form: &Form) -> i32 {
        match self.picked_kind(form) {
            NUMBER_LITERAL if form.value(self.value).is_some_and(|v| v.option() == OPTION_VARIABLE) => NUMBER_VARIABLE,
            kind => kind,
        }
    }

    fn sync(&self, form: &mut Form) {
        let kind = self.picked_kind(form);
        if let Some(v) = form.value_mut(self.value) {
            v.set_filter(if kind == VARIABLE_TEXT { PickFilter::TextConnector } else { PickFilter::Any });
            v.set_accepts(if kind == VARIABLE_TEXT { Accepts::VariableOrEmpty } else { Accepts::NumberOrVariable });
        }
        form.set_visible(self.value, kind != CUSTOM_MESSAGE);
        form.set_visible(self.message, kind == CUSTOM_MESSAGE);
    }

    fn kind_changed(&mut self, form: &mut Form) {
        if let Some(v) = form.value(self.value) {
            if v.accepts() == Accepts::VariableOrEmpty && v.is_empty() {
                self.variable = NO_VARIABLE_ID.to_string();
            } else if let Some(selected) = v.selected() {
                self.variable = selected.id.clone();
            }
        }
        self.sync(form);
        let kind = self.picked_kind(form);
        if kind != CUSTOM_MESSAGE
            && let Some(v) = form.value_mut(self.value).filter(|v| v.error().is_some())
        {
            v.typed(if kind == VARIABLE_TEXT { "" } else { "0" });
        }
    }

    fn entry(&self, form: &Form) -> codec::Row {
        let message = if self.mode(form) == CUSTOM_MESSAGE { text(form, self.message) } else { String::new() };
        (codec::normalize_key(&text(form, self.key)), message)
    }

    fn int_params(&self, form: &Form) -> [i32; ROW_PARAMS] {
        let value = form.value(self.value);
        [self.mode(form), value.map_or(0, ValueOrVariable::number_value), value.map_or(sources::FURNI, ValueOrVariable::target)]
    }

    fn variable_id(&self, form: &Form) -> String {
        let value = form.value(self.value);
        if self.mode(form) == VARIABLE_TEXT && value.is_some_and(ValueOrVariable::is_empty) {
            return NO_VARIABLE_ID.to_string();
        }
        value.and_then(ValueOrVariable::selected).map_or_else(|| self.variable.clone(), |v: &WiredVariable| v.id.clone())
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if [NUMBER_VARIABLE, VARIABLE_TEXT].contains(&self.mode(form))
            && let Some(v) = form.value_mut(self.value)
        {
            self.variable = v.finalize_selection(history);
        }
    }

    fn problem(&self, form: &Form) -> Option<Caption> {
        if let Some(error) = codec::key_error(&text(form, self.key)) {
            return Some(Caption::key(error));
        }
        let mode = self.mode(form);
        let value = form.value(self.value)?;
        if !(NUMBER_LITERAL..=CUSTOM_MESSAGE).contains(&mode) || !codec::is_target(value.target()) {
            return Some(Caption::key(INVALID_DATAFRAME));
        }
        if mode == CUSTOM_MESSAGE {
            let too_long = text(form, self.message).len() > codec::MAX_MESSAGE_BYTES;
            return too_long
                .then(|| Caption::Params { key: TOO_MUCH_TEXT.into(), params: vec![("limit", codec::MAX_MESSAGE_BYTES.to_string())] });
        }
        if mode == VARIABLE_TEXT && value.is_empty() {
            return None;
        }
        if let Some(error) = value.error() {
            return Some(Caption::key(error.key().0));
        }
        let picked = value.option() == OPTION_VARIABLE && value.selected().is_some_and(|v| v.has_value && v.target == value.target());
        (mode != NUMBER_LITERAL && !picked).then(|| Caption::key(SELECT_SOURCE_VARIABLE))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendLinkDataframe {
    rows: Rows,
    entries: Vec<Row>,
}

impl SendLinkDataframe {
    fn shown(&self) -> &[Row] {
        &self.entries[..self.rows.count]
    }
}

impl Logic for SendLinkDataframe {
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
        let mut params = Vec::with_capacity(PARAMS);
        params.push(self.rows.count as i32);
        params.extend(self.entries.iter().flat_map(|e| e.int_params(form)));
        params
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
        for (i, entry) in self.shown().iter().enumerate() {
            if let Some(error) = entry.problem(form) {
                return Some(row_problem(i, error));
            }
            let key = codec::normalize_key(&text(form, entry.key));
            if keys.contains(&key) {
                return Some(Caption::key(DUPLICATED_KEY));
            }
            keys.push(key);
        }
        codec::storage_error(&self.string_param(form), &self.int_params(form), &self.variable_ids(form)).map(Caption::key)
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        for entry in &mut self.entries[..self.rows.count] {
            entry.finalize(form, history);
        }
    }
}
