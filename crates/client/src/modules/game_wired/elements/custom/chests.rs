use super::super::super::controls::{NumberInput, TextInput};
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Radio, RadioItem, collapsible, section};
use super::super::super::value::Init;
use super::variables::{GLOBAL_AND_CONTEXT, comparison, finalize_value, init_value, value_id, value_of, value_section};
use super::{
    Captured, Def, Logic, Request, checked, dropdown, dropdown_value, hand_items, number, number_value, p, radio, radio_value,
    select_hand_item, set_checked, set_dropdown, set_number, set_radio,
};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

fn literal_or_variable<'a>(def: &'a Def, option: i32, literal: i32) -> (&'a str, i32) {
    if option == 0 { (NO_VARIABLE_ID, literal) } else { (def.variable(0), 1) }
}

macro_rules! selector_filter {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            value: ControlId,
        }

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                let (value, block) = value_section(form, Some("setfilter"), (1, 1000), false, (0, 0));
                form.blocks.push(block);
                Self { value }
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                let option = def.int(1);
                let (variable, literal) = literal_or_variable(def, option, def.int(0));
                let init = Init { variable_id: variable, target: def.int(2), option, literal, primary: None, same_holder: false };
                init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                let (option, number, target, _) = value_of(form, self.value);
                vec![number, option, target]
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                vec![value_id(form, self.value)]
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                finalize_value(form, self.value, history);
            }
        }
    };
}

selector_filter!(FurniSelectorFilter);
selector_filter!(UserSelectorFilter);

const REMOTE_VALUE_WIDTH: i32 = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteSelector {
    kind: ControlId,
    filter: ControlId,
    value: ControlId,
}

impl Logic for RemoteSelector {
    fn build(form: &mut Form) -> Self {
        let kind = radio(form, &[(0, p("remote_selection.type.0")), (1, p("remote_selection.type.1"))], 1);
        let value = number(form, NumberInput::new(0, 0, i32::MAX, REMOTE_VALUE_WIDTH, 0, false));
        let mut with_value = RadioItem::text(1, p("remote_selection.filter.1"));
        with_value.beside = Some(Block::Control(value));
        let filter = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("remote_selection.filter.0")), with_value], 1)));
        form.blocks.extend([
            section(p("remote_selection.type"), Block::Control(kind)),
            section(p("remote_selection.filter"), Block::Control(filter)),
        ]);
        Self { kind, filter, value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.kind, def.int(0));
        let value = def.int(1);
        set_radio(form, self.filter, i32::from(value > 0));
        set_number(form, self.value, value);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let value = if radio_value(form, self.filter) == 1 { number_value(form, self.value) } else { 0 };
        vec![radio_value(form, self.kind), value]
    }
}

const USER_HAND_ITEMS: [i32; 8] = [0, 2, 5, 7, 8, 9, 10, 27];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsersWithHandItem {
    item: ControlId,
    capture: ControlId,
}

impl Logic for UsersWithHandItem {
    fn build(form: &mut Form) -> Self {
        let item = hand_items(form, &USER_HAND_ITEMS);
        let capture = form.add(Control::Button(p("capture.handitem")));
        form.blocks.push(section(p("handitem"), Block::List(List::vertical(vec![Block::Control(item), Block::Control(capture)]))));
        Self { item, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        select_hand_item(form, self.item, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let item = dropdown_value(form, self.item);
        vec![if item == -1 { 0 } else { item }]
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureHandItem } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: Captured) {
        let Captured::HandItem(item) = value else { return };
        select_hand_item(form, self.item, item);
    }
}

const NAMES_HEIGHT: i32 = 140;
const NAMES_LENGTH: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsersByName {
    names: ControlId,
}

impl Logic for UsersByName {
    fn build(form: &mut Form) -> Self {
        let mut area = TextInput::new(NAMES_LENGTH);
        area.area = Some(NAMES_HEIGHT);
        let names = form.add(Control::Input(area));
        form.blocks.push(section(p("enter_names"), Block::Control(names)));
        Self { names }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        if let Some(t) = form.input_mut(self.names) {
            t.set(&def.string().replace('\t', "\r"));
        }
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        form.input(self.names).map(|t| t.area_text().replace('\n', "\t")).unwrap_or_default()
    }
}

macro_rules! chest_amount {
    ($name:ident, $source:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            comparison: ControlId,
            amount: ControlId,
        }

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                let comparison = comparison(form);
                let (amount, block) = value_section(form, Some("chest_compare_amount"), (0, 1_000_000), false, $source);
                form.blocks.extend([section(p("comparison_selection"), Block::Control(comparison)), block]);
                Self { comparison, amount }
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                let option = def.int(1);
                let (variable, literal) = literal_or_variable(def, option, def.int(0));
                let init = Init { variable_id: variable, target: def.int(2), option, literal, primary: None, same_holder: false };
                init_value(def, form, self.amount, &GLOBAL_AND_CONTEXT, init);
                set_radio(form, self.comparison, def.int(3));
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                let (option, number, target, _) = value_of(form, self.amount);
                vec![number, option, target, radio_value(form, self.comparison)]
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                vec![value_id(form, self.amount)]
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                finalize_value(form, self.amount, history);
            }
        }
    };
}

chest_amount!(ChestHasAmount, (1, 0));
chest_amount!(ChestHasItemTypes, (2, 0));

const MODE_ALL: i32 = 1;
const REWARD_TEXT_HEIGHT: i32 = 45;
const REWARD_TEXT_LENGTH: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveFromChest {
    mode: ControlId,
    amount: ControlId,
    text: ControlId,
    show: ControlId,
}

impl GiveFromChest {
    fn build_base(form: &mut Form) -> (Self, [Block; 3]) {
        let mode = radio(form, &[(0, p("rewarding_mode.0")), (1, p("rewarding_mode.1"))], 1);
        let (amount, amount_block) = value_section(form, Some("amount_to_give"), (1, i32::MAX), false, (1, 1));
        let mut area = TextInput::new(REWARD_TEXT_LENGTH);
        area.area = Some(REWARD_TEXT_HEIGHT);
        area.tooltip = Some("wiredfurni.reward_contract.reward_popup.text.tooltip".into());
        let text = form.add(Control::Input(area));
        let show = form.add(Control::Checks(Checks::new(vec![(0, Caption::key("wiredfurni.reward_contract.reward_popup.show_by_default"))])));
        let popup = section(
            Caption::key("wiredfurni.reward_contract.reward_popup"),
            Block::List(List::vertical(vec![Block::Control(text), Block::Control(show)])),
        );
        (Self { mode, amount, text, show }, [section(p("rewarding_mode"), Block::Control(mode)), amount_block, popup])
    }

    fn all(&self, form: &Form) -> bool {
        radio_value(form, self.mode) == MODE_ALL
    }

    fn edit_start(&self, def: &Def, form: &mut Form) {
        let mode = def.int(0);
        set_radio(form, self.mode, mode);
        let (mut literal, option, target) = (def.int(1), def.int(2), def.int(3));
        let mut variable = def.variable(0);
        if mode == 0 {
            if option == 0 {
                variable = NO_VARIABLE_ID;
            } else {
                literal = 1;
            }
        } else {
            variable = NO_VARIABLE_ID;
            literal = 1;
        }
        form.set_section_disabled(self.amount, mode == MODE_ALL);
        let init = Init { variable_id: variable, target, option, literal, primary: None, same_holder: false };
        init_value(def, form, self.amount, &GLOBAL_AND_CONTEXT, init);
        set_checked(form, self.show, 0, def.flag(4));
        if let Some(t) = form.input_mut(self.text) {
            t.set_area(def.string());
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.amount);
        vec![radio_value(form, self.mode), number, option, target, i32::from(checked(form, self.show, 0))]
    }

    fn string_param(&self, form: &Form) -> String {
        form.input(self.text).map(|t| t.area_text()).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveCurrencyFromChest {
    base: GiveFromChest,
    category: ControlId,
}

impl Logic for GiveCurrencyFromChest {
    fn build(form: &mut Form) -> Self {
        let category = dropdown(form, vec![(11, p("earnings_category.11")), (13, p("earnings_category.13"))]);
        let open = form.add(Control::Expand(false));
        let (base, blocks) = GiveFromChest::build_base(form);
        form.blocks.extend(blocks);
        form.blocks.push(collapsible(p("earnings_category"), Block::Control(category), open));
        Self { base, category }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.base.edit_start(def, form);
        set_dropdown(form, self.category, def.int(5));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = self.base.int_params(form);
        params.push(dropdown_value(form, self.category));
        params
    }

    fn string_param(&self, form: &Form) -> String {
        self.base.string_param(form)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.base.amount)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.base.mode {
            form.set_section_disabled(self.base.amount, self.base.all(form));
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.base.amount, history);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveItemsFromChest {
    base: GiveFromChest,
    iteration: ControlId,
}

impl GiveItemsFromChest {
    fn refresh(&self, form: &mut Form) {
        let all = self.base.all(form);
        form.set_section_disabled(self.base.amount, all);
        form.set_section_disabled(self.iteration, all);
    }
}

impl Logic for GiveItemsFromChest {
    fn build(form: &mut Form) -> Self {
        let iteration = radio(form, &(0..3).map(|i| (i, p(&format!("chest_iteration_type.{i}")))).collect::<Vec<_>>(), 1);
        let open = form.add(Control::Expand(false));
        let (base, blocks) = GiveFromChest::build_base(form);
        form.blocks.extend(blocks);
        form.blocks.push(collapsible(p("chest_iteration_type"), Block::Control(iteration), open));
        Self { base, iteration }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.base.edit_start(def, form);
        set_radio(form, self.iteration, def.int(5));
        self.refresh(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = self.base.int_params(form);
        params.push(radio_value(form, self.iteration));
        params
    }

    fn string_param(&self, form: &Form) -> String {
        self.base.string_param(form)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.base.amount)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.base.mode {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.base.amount, history);
    }
}
