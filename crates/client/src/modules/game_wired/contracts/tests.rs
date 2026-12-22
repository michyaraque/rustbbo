use proto::messages::{
    ChestItemType, ContractTerms, TRADE_REQUIREMENT_COIN, TRADE_REQUIREMENT_FURNI, TradeRequirementNode, TradeRequirementRule,
    TradeRulesDefinition, WiredContract,
};

use super::rules::{Keys, RulePart};
use super::window::{ContractKind, ContractWindow, RuleRequest};
use super::*;

fn coins(amount: i32) -> TradeRequirementNode {
    TradeRequirementNode { kind: TRADE_REQUIREMENT_COIN, amount, item_type: None }
}

fn furni(type_id: i32) -> TradeRequirementNode {
    let item = ChestItemType { is_wall_item: false, type_id, legacy_poster_id: String::new() };
    TradeRequirementNode { kind: TRADE_REQUIREMENT_FURNI, amount: 2, item_type: Some(item) }
}

fn rule(nodes: &[TradeRequirementNode]) -> TradeRequirementRule {
    TradeRequirementRule { nodes: nodes.to_vec() }
}

fn payment(rules: Vec<TradeRequirementRule>) -> WiredContract {
    WiredContract {
        id: 12,
        definition: TradeRulesDefinition { you_give: Some(rules), you_get: None },
        terms: ContractTerms::Payment { mode: 1, receive_text: "a pass".into(), layout_type: "games".into() },
    }
}

fn open(contract: &WiredContract) -> (ContractWindow, Keys) {
    let mut keys = Keys::default();
    let mut window = ContractWindow::new(ContractKind::of(contract).unwrap());
    window.load(&mut keys, contract, true);
    (window, keys)
}

fn rules(window: &ContractWindow) -> Vec<ControlId> {
    let form = &window.window.form;
    let enabled = form.enabled_controls();
    enabled.into_iter().filter(|id| matches!(form.control(*id), Some(Control::Rule(_)))).collect()
}

fn press(window: &mut ContractWindow, keys: &mut Keys, id: ControlId, part: RulePart) -> Option<RuleRequest> {
    if let Some(Control::Rule(rule)) = window.window.form.control_mut(id) {
        rule.press(part.code());
    }
    window.pressed(keys, id)
}

#[test]
fn every_contract_saves_what_it_was_given() {
    let trade = WiredContract {
        id: 13,
        definition: TradeRulesDefinition { you_give: Some(vec![rule(&[coins(3)])]), you_get: Some(rule(&[furni(8), coins(1)])) },
        terms: ContractTerms::Trade,
    };
    let reward = WiredContract {
        id: 14,
        definition: TradeRulesDefinition { you_give: None, you_get: Some(rule(&[coins(9)])) },
        terms: ContractTerms::Reward { category: 13, show_dialog: true, text: "well\ndone".into() },
    };
    for contract in [payment(vec![rule(&[coins(5), furni(7)]), rule(&[furni(9)])]), trade, reward] {
        assert_eq!(open(&contract).0.contract(), contract);
    }
}

#[test]
fn contracts_without_their_rules_do_not_open() {
    let mut contract = payment(Vec::new());
    contract.definition.you_give = None;
    assert_eq!(ContractKind::of(&contract), None);
    contract.terms = ContractTerms::Unknown(9);
    assert_eq!(ContractKind::of(&contract), None);
}

#[test]
fn rules_are_added_up_to_three_and_empty_ones_are_not_saved() {
    let (mut window, mut keys) = open(&payment(Vec::new()));
    let add = ControlId(window.window.form.controls.iter().position(|c| matches!(c, Control::Button(_))).unwrap());
    assert_eq!(rules(&window).len(), 1);
    window.pressed(&mut keys, add);
    window.pressed(&mut keys, add);
    assert_eq!(rules(&window).len(), 3);
    assert!(!window.window.form.enabled_controls().contains(&add));
    assert_eq!(window.contract().definition.you_give, Some(Vec::new()));
}

#[test]
fn removing_a_rule_moves_the_next_ones_up() {
    let (mut window, mut keys) = open(&payment(vec![rule(&[coins(1)]), rule(&[coins(2)]), rule(&[coins(3)])]));
    let second = rules(&window)[1];
    press(&mut window, &mut keys, second, RulePart::Close);
    assert_eq!(rules(&window).len(), 2);
    assert_eq!(window.contract().definition.you_give, Some(vec![rule(&[coins(1)]), rule(&[coins(3)])]));
}

#[test]
fn elements_are_added_edited_and_removed_in_their_rule() {
    let (mut window, mut keys) = open(&payment(vec![rule(&[coins(1)]), rule(&[coins(2)])]));
    let [first, second] = rules(&window)[..] else { panic!("two rules") };
    let Some(RuleRequest::Add(key)) = press(&mut window, &mut keys, second, RulePart::Add) else { panic!("asks for an element") };
    window.add_node(&mut keys, key, furni(4));
    let Some(RuleRequest::Edit(key, node)) = press(&mut window, &mut keys, first, RulePart::Node(0)) else { panic!("edits the element") };
    assert_eq!(node, coins(1));
    window.update_node(key, coins(50));
    assert_eq!(window.contract().definition.you_give, Some(vec![rule(&[coins(50)]), rule(&[coins(2), furni(4)])]));
    assert_eq!(press(&mut window, &mut keys, second, RulePart::RemoveNode(0)), None);
    assert_eq!(window.contract().definition.you_give, Some(vec![rule(&[coins(50)]), rule(&[furni(4)])]));
}

#[test]
fn an_element_of_a_removed_rule_is_dropped() {
    let (mut window, mut keys) = open(&payment(vec![rule(&[coins(1)]), rule(&[coins(2)])]));
    let second = rules(&window)[1];
    let Some(RuleRequest::Add(key)) = press(&mut window, &mut keys, second, RulePart::Add) else { panic!("asks for an element") };
    press(&mut window, &mut keys, second, RulePart::Close);
    window.add_node(&mut keys, key, furni(4));
    assert_eq!(window.contract().definition.you_give, Some(vec![rule(&[coins(1)])]));
}

#[test]
fn earnings_need_a_reward_in_credits() {
    let category = |nodes: &[TradeRequirementNode]| {
        let contract = WiredContract {
            id: 1,
            definition: TradeRulesDefinition { you_give: None, you_get: Some(rule(nodes)) },
            terms: ContractTerms::Reward { category: 11, show_dialog: false, text: String::new() },
        };
        let (mut window, _) = open(&contract);
        for control in &mut window.window.form.controls {
            if let Control::Expand(open) = control {
                *open = true;
            }
        }
        let form = &window.window.form;
        form.enabled_controls().iter().any(|id| form.dropdown(*id).is_some())
    };
    assert!(category(&[furni(3), coins(1)]));
    assert!(!category(&[furni(3)]));
}

#[test]
fn rule_parts_round_trip_their_codes() {
    for part in [
        RulePart::Body,
        RulePart::Close,
        RulePart::Add,
        RulePart::Node(0),
        RulePart::RemoveNode(0),
        RulePart::Node(4),
        RulePart::RemoveNode(4),
    ] {
        assert_eq!(RulePart::of(part.code()), Some(part));
    }
    assert_eq!(RulePart::of(-1), None);
}
