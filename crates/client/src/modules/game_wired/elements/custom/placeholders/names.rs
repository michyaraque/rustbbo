use super::super::{Def, Logic, Request, p, radio_value, set_radio};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, List, Radio, RadioItem, Text, section};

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
pub(super) struct PlaceholderName {
    pub(super) input: ControlId,
    index: usize,
    prefix: &'static str,
}

impl PlaceholderName {
    pub(super) fn build(form: &mut Form, title: Caption, prefix: &'static str) -> Self {
        let mut input = TextInput::new(NAME_LENGTH);
        input.restrict = Some(NAME_RESTRICT);
        let input = form.add(Control::Input(input));
        let text =
            Text { html: true, selectable: true, lines: Some(PREVIEW_LINES), ..Text::multiline(preview(form.metrics().yellow_text_color, prefix, "")) };
        let index = form.blocks.len();
        form.blocks.push(section(title, Block::List(List::vertical(vec![Block::Control(input), Block::Text(text)]))));
        Self { input, index, prefix }
    }

    pub(super) fn name(&self, form: &Form) -> String {
        normalized(&form.input(self.input).map(|t| t.text.clone()).unwrap_or_default())
    }

    pub(super) fn set(&self, form: &mut Form, name: &str) {
        if let Some(t) = form.input_mut(self.input) {
            t.set(name);
        }
        self.refresh(form);
    }

    pub(super) fn refresh(&self, form: &mut Form) {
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
pub(super) struct PlaceholderType {
    pub(super) options: ControlId,
    pub(super) delimiter: ControlId,
}

impl PlaceholderType {
    pub(super) fn build(form: &mut Form, kind: Option<&str>) -> Self {
        let kind = kind.map_or(String::new(), |k| format!("{k}."));
        let mut input = TextInput::new(DELIMITER_LENGTH);
        input.width = Some(DELIMITER_WIDTH);
        let delimiter = form.add(Control::Input(input));
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(p("texts.select_delimiter")) };
        let named = Block::List(List::line(vec![Block::Text(label), Block::Control(delimiter)]));
        let mut multiple = RadioItem::text(1, p(&format!("texts.placeholder_type.{kind}2")));
        multiple.under = Some(named);
        let options =
            form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p(&format!("texts.placeholder_type.{kind}1"))), multiple], 1)));
        form.blocks.push(section(p("texts.placeholder_type"), Block::Control(options)));
        Self { options, delimiter }
    }

    pub(super) fn multiple(&self, form: &Form) -> bool {
        radio_value(form, self.options) == 1
    }

    pub(super) fn delimiter(&self, form: &Form) -> String {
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
