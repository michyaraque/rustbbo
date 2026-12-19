use ui::layout::Node;

use super::super::super::controls::TextInput;
use super::super::super::form::{Block, Caption, Control, ControlId, Form, List, Radio, RadioItem, Text, collapsible, section};
use super::super::super::style::{NAMED_INPUT_OFFSET, YELLOW_TEXT_COLOR};
use super::{Def, Logic, Request, p, radio, radio_value, set_radio, usage_info};
use crate::wired_variables::NO_VARIABLE_ID;
use crate::wired_varpick::{History, PickFilter, VariablePicker};

const NAME_LENGTH: usize = 32;
const NAME_RESTRICT: &str = "a-zA-Z_0-9 ";
const PREVIEW_KEY: &str = "wiredfurni.params.texts.placeholder_preview";
const PREVIEW_LINES: i32 = 3;
const DELIMITER_LENGTH: usize = 5;
const DELIMITER_WIDTH: i32 = 55;

fn normalized(name: &str) -> String {
    name.split(' ').collect::<Vec<_>>().join("_").to_lowercase()
}

fn preview(prefix: &str, name: &str) -> Caption {
    Caption::Replaced {
        key: PREVIEW_KEY.into(),
        replacements: vec![
            ("%placeholder%".into(), format!("{prefix}({})", name.to_lowercase())),
            ("#ffffaa".into(), format!("#{YELLOW_TEXT_COLOR:06x}")),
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
        let text = Text { html: true, lines: Some(PREVIEW_LINES), ..Text::multiline(preview(prefix, "")) };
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
        if let Some(t) = form.input_mut(self.input)
            && t.text != name
        {
            t.set(&name);
        }
        if let Some(Block::Section(s)) = form.blocks.get_mut(self.index)
            && let Block::List(l) = s.child.as_mut()
            && let Some(Block::Text(t)) = l.items.get_mut(1)
        {
            t.caption = preview(self.prefix, &name);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaceholderType {
    options: ControlId,
    delimiter: ControlId,
}

impl PlaceholderType {
    fn build(form: &mut Form, kind: &str) -> Self {
        let mut input = TextInput::new(DELIMITER_LENGTH);
        input.width = Some(DELIMITER_WIDTH);
        let delimiter = form.add(Control::Input(input));
        let label = Text { y: NAMED_INPUT_OFFSET, ..Text::stretch(p("texts.select_delimiter")) };
        let named = Block::List(List::line(vec![Block::Text(label), Block::Control(delimiter)]));
        let mut multiple = RadioItem::text(1, p(&format!("texts.placeholder_type.{kind}.2")));
        multiple.under = Some(named);
        let options = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p(&format!("texts.placeholder_type.{kind}.1"))), multiple], 1)));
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
                let kind = PlaceholderType::build(form, $kind);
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
        let plain = selected.as_ref().is_none_or(|v| v.text_connector.is_none());
        if let Some(r) = form.radio_mut(self.mode) {
            if let Some(item) = r.items.iter_mut().find(|i| i.id == 1) {
                item.disabled = plain;
            }
            if plain {
                r.select(0);
            }
        }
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
        let info = Text { half: true, ..Text::multiline(p("texts.variable_display_type.2.info")) };
        let mut text_mode = RadioItem::text(1, p("texts.variable_display_type.2"));
        text_mode.under = Some(Block::Text(info));
        let mode = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("texts.variable_display_type.1")), text_mode], 1)));
        form.blocks.push(section(p("texts.variable_input_type"), Block::Control(mode)));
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
        form.blocks.push(usage_info("wiredfurni.params.chest_item_type_scanner.info"));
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
