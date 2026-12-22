mod capture;
mod global;
mod names;
mod time;
mod variable;

use ui::layout::Node;

use super::p;
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, Radio, RadioItem, Text, section};
use crate::modules::game_wired::varpick::VariablePicker;

pub use self::capture::{ChestItemTypeScanner, VariableCapturer};
pub use self::global::GlobalPlaceholder;
pub use self::names::{FurniNamePlaceholder, UsernamePlaceholder};
pub use self::time::{VariableTimeUtil, set_subvariable_mask, subvariable_creator, subvariable_mask};
pub use self::variable::VariablePlaceholder;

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
