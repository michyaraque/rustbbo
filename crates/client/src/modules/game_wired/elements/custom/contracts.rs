use super::super::super::input_sources::SourceBase;
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, named_number, number_value, p, radio, radio_value, set_checked, set_number, set_radio};
use crate::modules::game_wired::controls::NumberInput;
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Form, List, Section, Text, TitleSource, collapsible, section,
};
use crate::modules::game_wired::value::{Init, OPTION_LITERAL};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const NO_MULTIPLIER: i32 = 0;
const AUTO_MULTIPLIER: i32 = 2;
const MULTIPLIER_RANGE: (i32, i32) = (1, 500);
const AMOUNT_RANGE: (i32, i32) = (1, 100_000);
const TIMEOUT_WIDTH: i32 = 45;

fn multiplier_title(mode: i32) -> Caption {
    p(if mode == AUTO_MULTIPLIER { "contract.multiplier_selection2" } else { "contract.multiplier_selection" })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitiateTransaction {
    mode: ControlId,
    amount: ControlId,
    amount_block: usize,
    timed: ControlId,
    timeout: ControlId,
}

impl InitiateTransaction {
    fn mode_changed(&self, form: &mut Form) {
        let mode = radio_value(form, self.mode);
        if let Some(Block::Section(Section { title, .. })) = form.blocks.get_mut(self.amount_block) {
            *title = TitleSource::Fixed(multiplier_title(mode));
        }
        form.set_section_disabled(self.amount, mode == NO_MULTIPLIER);
    }
}

impl Logic for InitiateTransaction {
    fn build(form: &mut Form) -> Self {
        let mode = radio(form, &[(0, p("contract.mode.0")), (1, p("contract.mode.1")), (2, p("contract.mode.2"))], 1);
        form.blocks.push(section(p("contract.mode"), Block::Control(mode)));
        let (amount, amount_section) = value_section(form, Some("contract.multiplier_selection"), MULTIPLIER_RANGE, false, (2, 1));
        let amount_block = form.blocks.len();
        form.blocks.push(amount_section);
        let seconds = NumberInput::new(300, 30, 3600, TIMEOUT_WIDTH, 0, false);
        let (timeout, named) = named_number(form, seconds, "wiredfurni.params.contract.timeout.selection");
        let timed = form.add(Control::Checks(Checks::new(vec![(0, p("contract.timeout.desc"))]).with_under(0, named)));
        form.blocks.push(section(p("contract.timeout"), Block::Control(timed)));
        Self { mode, amount, amount_block, timed, timeout }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.mode, def.int(0));
        let option = def.int(2);
        let (variable_id, literal) = if option == OPTION_LITERAL { (NO_VARIABLE_ID, def.int(1)) } else { (def.variable(0), 1) };
        let init = Init { variable_id, target: def.int(3), option, literal, primary: None, same_holder: false };
        init_value(def, form, self.amount, &GLOBAL_AND_CONTEXT, init);
        set_checked(form, self.timed, 0, def.flag(4));
        set_number(form, self.timeout, def.int(5));
        self.mode_changed(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.amount);
        let timed = i32::from(checked(form, self.timed, 0));
        vec![radio_value(form, self.mode), number, option, target, timed, number_value(form, self.timeout)]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.amount)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.mode {
            self.mode_changed(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.amount, history);
    }
}

const FURNI_ELEMENT: i32 = 1;
const SIDE_PARAMS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Side {
    enabled: ControlId,
    kind: ControlId,
    amount: ControlId,
}

impl Side {
    fn build(form: &mut Form, name: &str, source: (usize, usize)) -> Self {
        let kinds = [0, 1].map(|id| (id, p(&format!("custom_contract.element_type_selection.{id}"))));
        let kind = radio(form, &kinds, 2);
        let kind_section = section(p("custom_contract.element_type_selection"), Block::Control(kind));
        let (amount, amount_section) = value_section(form, Some("custom_contract.amount_selection"), AMOUNT_RANGE, false, source);
        let gap = Block::Gap(form.metrics().section_spacing);
        let element = Block::List(List::vertical(vec![kind_section, gap, amount_section]).spaced(0));
        let option = p(&format!("custom_contract.enable_{name}"));
        let enabled = form.add(Control::Checks(Checks::new(vec![(0, option)]).with_under(0, element)));
        let open = form.add(Control::Expand(false));
        form.blocks.push(collapsible(p(&format!("custom_contract.{name}")), Block::Control(enabled), open));
        Self { enabled, kind, amount }
    }

    fn load(&self, def: &Def, form: &mut Form, index: usize) {
        let at = index * SIDE_PARAMS;
        let enabled = def.flag(at);
        let option = def.int(at + 2);
        let variable_id = if enabled && option != OPTION_LITERAL { def.variable(index) } else { NO_VARIABLE_ID };
        let literal = if enabled && option == OPTION_LITERAL { def.int(at + 3) } else { 1 };
        set_checked(form, self.enabled, 0, enabled);
        set_radio(form, self.kind, def.int(at + 1));
        let init = Init { variable_id, target: def.int(at + 4), option, literal, primary: None, same_holder: false };
        init_value(def, form, self.amount, &GLOBAL_AND_CONTEXT, init);
    }

    fn int_params(&self, form: &Form) -> [i32; SIDE_PARAMS] {
        let (option, number, target, _) = value_of(form, self.amount);
        [i32::from(checked(form, self.enabled, 0)), radio_value(form, self.kind), option, number, target]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomContract {
    sides: [Side; 2],
}

impl Logic for CustomContract {
    fn build(form: &mut Form) -> Self {
        let warning = Text::multiline(p("custom_contract.usage_warning")).colored(form.metrics().red_text_color);
        let open = form.add(Control::Expand(true));
        form.blocks.push(collapsible(p("general_box_warning"), Block::Text(warning), open));
        let payment = Side::build(form, "payment", (2, 0));
        let reward = Side::build(form, "reward", (3, 1));
        form.blocks.push(Block::Splitter);
        Self { sides: [payment, reward] }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        for (index, side) in self.sides.iter().enumerate() {
            side.load(def, form, index);
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Furni
            && self.sides.get(id).is_some_and(|s| !checked(form, s.enabled, 0) || radio_value(form, s.kind) != FURNI_ELEMENT)
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        self.sides.iter().flat_map(|s| s.int_params(form)).collect()
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        self.sides.iter().map(|s| value_id(form, s.amount)).collect()
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        for side in &self.sides {
            finalize_value(form, side.amount, history);
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{Specifics, WiredDefinition, WiredKind, WiredVariable};

    use super::*;
    use crate::modules::game_wired::elements::tests::def;
    use crate::modules::game_wired::elements::{EditContext, Element, find};
    use crate::modules::game_wired::sources::{GLOBAL, USERS};

    fn open(kind: WiredKind, code: i32, ints: &[i32], ids: &[&str]) -> (Element, Form) {
        let specifics = if kind == WiredKind::Addon { Specifics::Addon } else { Specifics::Action { delay_in_pulses: 0 } };
        let mut d: WiredDefinition = def(code, ints.to_vec(), "", specifics);
        d.variable_ids = ids.iter().map(|id| id.to_string()).collect();
        let named =
            |id: &str, target| WiredVariable { id: id.into(), name: format!("v{id}"), target, has_value: true, ..WiredVariable::default() };
        let all = [named("4", GLOBAL), named("5", USERS)];
        let mut form = Form::default();
        let mut element = find(kind, code).unwrap().build(&mut form);
        element.edit_start(&d, EditContext { variables: Some(&all), context_visible: true, ..EditContext::default() }, &mut form);
        (element, form)
    }

    fn assert_round_trip(kind: WiredKind, code: i32, ints: &[i32], ids: &[&str]) {
        let (element, form) = open(kind, code, ints, ids);
        assert_eq!(
            (element.int_params(&form), element.variable_ids(&form)),
            (ints.to_vec(), ids.iter().map(|id| id.to_string()).collect())
        );
    }

    #[test]
    fn transactions_round_trip_every_multiplier_mode() {
        assert_round_trip(WiredKind::Action, 47, &[0, 1, 0, 0, 0, 300], &["n"]);
        assert_round_trip(WiredKind::Action, 47, &[1, 25, 0, USERS, 1, 60], &["n"]);
        assert_round_trip(WiredKind::Action, 47, &[2, 1, 1, GLOBAL, 1, 3600], &["4"]);
    }

    #[test]
    fn a_literal_multiplier_forgets_the_stored_variable() {
        let (element, form) = open(WiredKind::Action, 47, &[1, 9, 0, GLOBAL, 0, 300], &["4"]);
        assert_eq!((element.int_params(&form)[1], element.variable_ids(&form)), (9, vec!["n".to_string()]));
    }

    #[test]
    fn the_mode_disables_and_renames_the_multiplier() {
        let (mut element, mut form) = open(WiredKind::Action, 47, &[0, 1, 0, 0, 0, 300], &["n"]);
        let amount = |form: &Form| form.enabled_controls().iter().any(|id| form.value(*id).is_some());
        assert!(!amount(&form));
        let mode = ControlId(form.controls.iter().position(|c| matches!(c, Control::Radio(_))).unwrap());
        set_radio(&mut form, mode, AUTO_MULTIPLIER);
        element.changed(&mut form, Some(mode));
        assert!(amount(&form));
        let titled = |b: &Block| matches!(b, Block::Section(Section { title: TitleSource::Fixed(t), .. }) if *t == multiplier_title(AUTO_MULTIPLIER));
        assert!(form.blocks.iter().any(titled));
    }

    #[test]
    fn custom_contracts_round_trip_both_sides() {
        assert_round_trip(WiredKind::Addon, 20, &[1, 1, 0, 40, 0, 1, 0, 1, 1, USERS], &["n", "5"]);
        assert_round_trip(WiredKind::Addon, 20, &[0, 0, 0, 1, 0, 1, 1, 0, 100_000, GLOBAL], &["n", "n"]);
    }

    #[test]
    fn a_disabled_side_opens_with_one_and_no_variable() {
        let (element, form) = open(WiredKind::Addon, 20, &[0, 1, 0, 77, GLOBAL, 0, 0, 1, 9, USERS], &["4", "5"]);
        assert_eq!(element.int_params(&form), vec![0, 1, 0, 1, GLOBAL, 0, 0, 1, 1, USERS]);
        assert_eq!(element.variable_ids(&form), vec!["n".to_string(); 2]);
        assert!(!form.enabled_controls().iter().any(|id| form.value(*id).is_some()));
    }
}
