use ui::layout::Node;

use super::super::codec::{
    self, MAX_COLUMN_LABEL_LENGTH, MAX_COLUMNS, MAX_DESCRIPTION_LENGTH, MAX_OFFSET_X, MAX_OVERRIDE_LENGTH, MAX_TITLE_LENGTH, MIN_OFFSET_X,
    USERNAME, VALUE, WIDTH_SMALL, WIDTH_XL,
};
use super::{Addon, CREATION, ENTRIES_LABEL_MIN, Ids, LAST_UPDATE, LEVEL, OTHER_TYPES, P, TEXT_CONNECTION, WIDTH_MEDIUM, key};
use crate::modules::game_wired::controls::{NumberInput, TextInput};
use crate::modules::game_wired::form::{Block, Caption, Checks, Control, Dropdown, DropdownOption, DropdownWidth, Form, List, section};
use crate::modules::game_wired::value::ValueOrVariable;
use crate::modules::game_wired::variables::TARGET_GLOBAL;
use crate::modules::game_wired::varpick::{PickFilter, VariablePicker};

const WIDTH_LARGE: i32 = 2;
const WIDTH_DROPDOWN: i32 = 82;
const LOCATION_FIELD: i32 = 32;

pub(super) fn default_label(kind: i32) -> &'static str {
    match kind {
        USERNAME => "Username",
        VALUE => "Value",
        LAST_UPDATE => "Last update",
        CREATION => "Creation",
        LEVEL => "Level",
        TEXT_CONNECTION => "Text",
        _ => "Column",
    }
}

fn type_caption(kind: i32) -> Caption {
    match kind {
        USERNAME => key("column.username"),
        VALUE => key("column.value"),
        LAST_UPDATE => key("column.last_update"),
        CREATION => key("column.creation"),
        LEVEL => key("column.level"),
        TEXT_CONNECTION => key("column.text_connection"),
        other => Caption::Raw(other.to_string()),
    }
}

pub(super) fn type_options(row: usize) -> Vec<DropdownOption> {
    let types: &[i32] = if row == 0 { &[USERNAME] } else { &OTHER_TYPES };
    types.iter().map(|&t| DropdownOption::new(t, type_caption(t))).collect()
}

pub(super) fn width_options() -> Vec<DropdownOption> {
    [(WIDTH_SMALL, "small"), (WIDTH_MEDIUM, "medium"), (WIDTH_LARGE, "large"), (WIDTH_XL, "xl")]
        .into_iter()
        .map(|(id, name)| DropdownOption::new(id, key(&format!("column_width.{name}"))))
        .collect()
}

pub(super) fn count_options() -> Vec<DropdownOption> {
    (1..=MAX_COLUMNS as i32).map(|n| DropdownOption::new(n, Caption::Raw(n.to_string()))).collect()
}

impl Addon {
    pub fn build(form: &mut Form) -> Self {
        let mut input = |max: usize, placeholder: Option<String>, show_limit: bool| {
            let mut t = TextInput::new(max);
            t.placeholder = placeholder;
            t.show_limit = show_limit;
            form.add(Control::Input(t))
        };
        let title = input(MAX_TITLE_LENGTH, None, true);
        let description = input(MAX_DESCRIPTION_LENGTH, None, true);
        let label_placeholder = Some(format!("{P}column_name"));
        let labels = std::array::from_fn(|_| input(MAX_COLUMN_LABEL_LENGTH, label_placeholder.clone(), false));
        let names = std::array::from_fn(|_| input(MAX_OVERRIDE_LENGTH, None, true));
        let mut dropdown = |width: DropdownWidth| form.add(Control::Dropdown(Dropdown::new(width)));
        let sort = dropdown(DropdownWidth::Flexible);
        let page_size = dropdown(DropdownWidth::OfText(key("entries_per_page"), ENTRIES_LABEL_MIN));
        let count = dropdown(DropdownWidth::Flexible);
        let types = std::array::from_fn(|_| dropdown(DropdownWidth::Flexible));
        let widths = std::array::from_fn(|_| dropdown(DropdownWidth::Fixed(WIDTH_DROPDOWN)));
        let multi = form.add(Control::Expand(false));
        let suggest = form.add(Control::Button(key("suggest")));
        let mut number = |min: i32, max: i32| form.add(Control::Number(NumberInput::new(0, min, max, LOCATION_FIELD, 0, false)));
        let tile_x = number(i32::MIN, i32::MAX);
        let tile_y = number(i32::MIN, i32::MAX);
        let offset_x = number(MIN_OFFSET_X, MAX_OFFSET_X);
        let altitude = number(i32::MIN, i32::MAX);
        let filter_variable = form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())));
        let operand = form.add(Control::Value(Box::new(
            ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::Any).with_targets(vec![TARGET_GLOBAL], false).with_source((0, 0)),
        )));
        let Block::Section(mut operand_section) = section(key("filter.operand"), Block::Control(operand)) else { unreachable!() };
        operand_section.header = false;
        operand_section.splitter = false;
        let compare =
            form.add(Control::Checks(Checks::new(vec![(0, key("filter.compare"))]).with_under(0, Block::Section(operand_section))));
        let inner = List::vertical(vec![section(key("filter.variable"), Block::Control(filter_variable)), Block::Control(compare)]);
        let filter = form.add(Control::Checks(Checks::new(vec![(0, key("filter.enabled"))]).with_under(0, Block::List(inner))));
        let filter_expand = form.add(Control::Expand(false));
        let ids = Ids {
            title,
            description,
            sort,
            page_size,
            count,
            types,
            labels,
            widths,
            multi,
            suggest,
            names,
            filter_expand,
            filter,
            filter_variable,
            compare,
            operand,
            tile_x,
            tile_y,
            offset_x,
            altitude,
        };
        let mut addon = Self {
            ids,
            first_block: form.blocks.len(),
            block_count: 0,
            config: None,
            invalid: false,
            context: None,
            variables: None,
            value_choices: false,
            no_persistent_user: false,
            too_many_choices: false,
            column_count: 2,
            last_types: [codec::UNUSED; MAX_COLUMNS],
            choices: Vec::new(),
            location_active: false,
            revision: 0,
        };
        let blocks = addon.blocks(form);
        addon.block_count = blocks.len();
        form.blocks.extend(blocks);
        addon
    }
}
