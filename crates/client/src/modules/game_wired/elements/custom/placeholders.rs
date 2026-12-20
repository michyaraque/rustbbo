use ui::layout::Node;

use super::super::super::controls::TextInput;
use super::super::super::form::{Block, Caption, Control, ControlId, Form, List, Radio, RadioItem, Text, collapsible, section};
use super::{Def, Logic, Request, p, radio, radio_value, set_radio, usage_info};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const NAME_LENGTH: usize = 32;
const NAME_RESTRICT: &str = "a-zA-Z_0-9 ";
const PREVIEW_KEY: &str = "wiredfurni.params.texts.placeholder_preview";
const PREVIEW_LINES: i32 = 3;
const DELIMITER_LENGTH: usize = 5;
const DELIMITER_WIDTH: i32 = 55;

fn normalized(name: &str) -> String {
    name.split(' ').collect::<Vec<_>>().join("_").to_lowercase()
}

fn preview(yellow: u32, prefix: &str, name: &str) -> Caption {
    Caption::Replaced {
        key: PREVIEW_KEY.into(),
        replacements: vec![
            ("%placeholder%".into(), format!("{prefix}({})", name.to_lowercase())),
            ("#ffffaa".into(), format!("#{yellow:06x}")),
        ],
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaceholderName {
    input: ControlId,
    index: usize,
    prefix: &'static str,
}

impl PlaceholderName {
    fn build(form: &mut Form, title: Caption, prefix: &'static str) -> Self {
        let mut input = TextInput::new(NAME_LENGTH);
        input.restrict = Some(NAME_RESTRICT);
        let input = form.add(Control::Input(input));
        let text = Text { html: true, lines: Some(PREVIEW_LINES), ..Text::multiline(preview(form.metrics().yellow_text_color, prefix, "")) };
        let index = form.blocks.len();
        form.blocks.push(section(title, Block::List(List::vertical(vec![Block::Control(input), Block::Text(text)]))));
        Self { input, index, prefix }
    }

    fn name(&self, form: &Form) -> String {
        normalized(&form.input(self.input).map(|t| t.text.clone()).unwrap_or_default())
    }

    fn set(&self, form: &mut Form, name: &str) {
        if let Some(t) = form.input_mut(self.input) {
            t.set(name);
        }
        self.refresh(form);
    }

    fn refresh(&self, form: &mut Form) {
        let name = self.name(form);
        let yellow = form.metrics().yellow_text_color;
        if let Some(t) = form.input_mut(self.input)
            && t.text != name
        {
            t.set(&name);
        }
        if let Some(Block::Section(s)) = form.blocks.get_mut(self.index)
            && let Block::List(l) = s.child.as_mut()
            && let Some(Block::Text(t)) = l.items.get_mut(1)
        {
            t.caption = preview(yellow, self.prefix, &name);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaceholderType {
    options: ControlId,
    delimiter: ControlId,
}

impl PlaceholderType {
    fn build(form: &mut Form, kind: Option<&str>) -> Self {
        let kind = kind.map_or(String::new(), |k| format!("{k}."));
        let mut input = TextInput::new(DELIMITER_LENGTH);
        input.width = Some(DELIMITER_WIDTH);
        let delimiter = form.add(Control::Input(input));
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(p("texts.select_delimiter")) };
        let named = Block::List(List::line(vec![Block::Text(label), Block::Control(delimiter)]));
        let mut multiple = RadioItem::text(1, p(&format!("texts.placeholder_type.{kind}2")));
        multiple.under = Some(named);
        let options = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p(&format!("texts.placeholder_type.{kind}1"))), multiple], 1)));
        form.blocks.push(section(p("texts.placeholder_type"), Block::Control(options)));
        Self { options, delimiter }
    }

    fn multiple(&self, form: &Form) -> bool {
        radio_value(form, self.options) == 1
    }

    fn delimiter(&self, form: &Form) -> String {
        if self.multiple(form) { form.input(self.delimiter).map(|t| t.text.clone()).unwrap_or_default() } else { String::new() }
    }
}

macro_rules! name_placeholder {
    ($name:ident, $kind:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            name: PlaceholderName,
            kind: PlaceholderType,
        }

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                let name = PlaceholderName::build(form, p("texts.placeholder_name"), "$");
                let kind = PlaceholderType::build(form, Some($kind));
                Self { name, kind }
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                let mut parts = def.string().split('\t');
                let name = parts.next().unwrap_or_default().to_string();
                let delimiter = parts.next().unwrap_or_default().to_string();
                self.name.set(form, &name);
                set_radio(form, self.kind.options, i32::from(def.flag(0)));
                if let Some(t) = form.input_mut(self.kind.delimiter) {
                    t.set(&delimiter);
                }
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                vec![i32::from(self.kind.multiple(form))]
            }

            fn string_param(&self, form: &Form) -> String {
                let name = self.name.name(form);
                if self.kind.multiple(form) { format!("{name}\t{}", self.kind.delimiter(form)) } else { name }
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                if control == self.name.input {
                    self.name.refresh(form);
                }
                Request::None
            }
        }
    };
}

name_placeholder!(UsernamePlaceholder, "user");
name_placeholder!(FurniNamePlaceholder, "furni");

fn display_mode(form: &mut Form, title: &str) -> ControlId {
    let info = Text { half: true, ..Text::multiline(p("texts.variable_display_type.2.info")) };
    let mut text_mode = RadioItem::text(1, p("texts.variable_display_type.2"));
    text_mode.under = Some(Block::Text(info));
    let mode = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("texts.variable_display_type.1")), text_mode], 1)));
    form.blocks.push(section(p(title), Block::Control(mode)));
    mode
}

fn text_mode_allowed(form: &mut Form, mode: ControlId, variable: Option<&proto::messages::WiredVariable>) {
    let plain = variable.is_none_or(|v| v.text_connector.is_none());
    if let Some(r) = form.radio_mut(mode) {
        if let Some(item) = r.items.iter_mut().find(|i| i.id == 1) {
            item.disabled = plain;
        }
        if plain {
            r.select(0);
        }
    }
}

fn picker(form: &mut Form) -> ControlId {
    form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())))
}

fn flat_name(name: &str) -> String {
    name.replacen('@', "", 1).replacen('~', "", 1).replace('.', "_")
}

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
            p.init(def.variables(), PickFilter::Capturable, variable, super::super::super::sources::CONTEXT);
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
            p.init(def.variables(), PickFilter::Capturable, variable, super::super::super::sources::CONTEXT);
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

const SUBVARIABLE_NAME_WIDTH: i32 = 85;
const TIME_SUBVARIABLES: [(i32, &str); 10] = [
    (1, "milliseconds_of_seconds"),
    (2, "seconds_of_minute"),
    (3, "minute_of_hour"),
    (4, "hour_of_day"),
    (5, "day_of_week"),
    (6, "day_of_month"),
    (7, "day_of_year"),
    (8, "week_of_year"),
    (9, "month_of_year"),
    (10, "year"),
];
const ADVANCED_TIME_SUBVARIABLES: [(i32, &str); 7] =
    [(20, "millisecond"), (21, "second"), (22, "minute"), (23, "hour"), (24, "day"), (25, "week"), (26, "month")];

pub fn subvariable_creator(form: &mut Form, prefix: &str, subvariables: &[(i32, &str)]) -> ControlId {
    let mut checks = super::super::super::form::Checks::new(
        subvariables.iter().map(|&(id, _)| (id, Caption::key(format!("{prefix}{id}")))).collect(),
    );
    for &(id, name) in subvariables {
        let mut input = TextInput::new(0);
        input.width = Some(SUBVARIABLE_NAME_WIDTH);
        input.readonly = true;
        input.set(name);
        let field = form.add(Control::Input(input));
        checks = checks.with_beside(id, Block::List(List::row(vec![Block::Spacer, Block::Control(field)])));
    }
    form.add(Control::Checks(checks))
}

pub fn subvariable_mask(form: &Form, id: ControlId) -> i32 {
    form.checks(id).map_or(0, |c| c.options.iter().zip(&c.selected).filter(|(_, on)| **on).fold(0, |m, ((o, _), _)| m | (1 << o)))
}

pub fn set_subvariable_mask(form: &mut Form, id: ControlId, mask: i32) {
    if let Some(c) = form.checks_mut(id) {
        for i in 0..c.options.len() {
            c.selected[i] = mask & (1 << c.options[i].0) != 0;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableTimeUtil {
    mode: ControlId,
    basic: ControlId,
    advanced: ControlId,
}

impl Logic for VariableTimeUtil {
    fn build(form: &mut Form) -> Self {
        let mode = super::dropdown(form, (0..3).map(|i| (i, p(&format!("time_util.mode.{i}")))).collect());
        let prefix = "wiredfurni.params.time_util.subvariable.";
        let basic = subvariable_creator(form, prefix, &TIME_SUBVARIABLES);
        let advanced = subvariable_creator(form, prefix, &ADVANCED_TIME_SUBVARIABLES);
        let open = form.add(Control::Expand(false));
        let info = Block::Text(Text::multiline(p("time_util.advanced_info")));
        form.blocks.extend([
            section(p("choose_type"), Block::Control(mode)),
            section(Caption::key("wiredfurni.params.create_subvariables"), Block::Control(basic)),
            collapsible(p("create_subvariables.advanced"), Block::List(List::vertical(vec![info, Block::Control(advanced)])), open),
        ]);
        Self { mode, basic, advanced }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let (mask, mode) = (def.int(0), def.int(1));
        set_subvariable_mask(form, self.basic, mask & 0xFFFF);
        set_subvariable_mask(form, self.advanced, ((mask as u32) & 0xFFFF_0000) as i32);
        let ruleset = def.def.context.ruleset_variables.as_deref().unwrap_or(&[]);
        let any = |f: fn(&proto::messages::WiredVariable) -> bool| ruleset.is_empty() || ruleset.iter().any(f);
        let mut options = Vec::new();
        if mode == 0 || any(|v| v.has_value) {
            options.push(super::super::super::form::DropdownOption::new(0, p("time_util.mode.0")));
        }
        if mode == 1 || any(|v| v.can_read_creation_time) {
            options.push(super::super::super::form::DropdownOption::new(1, p("time_util.mode.1")));
        }
        if mode == 2 || any(|v| v.can_read_last_update_time) {
            options.push(super::super::super::form::DropdownOption::new(2, p("time_util.mode.2")));
        }
        if let Some(d) = form.dropdown_mut(self.mode) {
            d.reinit(options, mode);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![subvariable_mask(form, self.basic) | subvariable_mask(form, self.advanced), super::dropdown_value(form, self.mode)]
    }
}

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
        let single = matches!(self.target(form), t if t == super::super::super::sources::CONTEXT || t == super::super::super::sources::GLOBAL);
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
        let sources = form.add(Control::SourceType(super::super::super::sources::SourceTypes::default()));
        let Block::Section(mut s) = section(p("variables.variable_selection"), Block::Control(picker)) else { unreachable!() };
        s.right.push(super::super::super::form::HeaderOption::SourceType(sources));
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
        let options = super::super::super::sources::merged_options(
            &[super::super::super::sources::GLOBAL, super::super::super::sources::CONTEXT],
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
