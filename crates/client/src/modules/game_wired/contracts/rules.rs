use proto::messages::{TRADE_REQUIREMENT_COIN, TradeRequirementNode, TradeRequirementRule};

use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, List};

pub const MAX_NODES: usize = 5;
const MAX_RULES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulePart {
    Body,
    Close,
    Add,
    Node(usize),
    RemoveNode(usize),
}

impl RulePart {
    pub fn code(self) -> i32 {
        match self {
            Self::Body => 0,
            Self::Close => 1,
            Self::Add => 2,
            Self::Node(i) => 3 + 2 * i as i32,
            Self::RemoveNode(i) => 4 + 2 * i as i32,
        }
    }

    pub fn of(code: i32) -> Option<Self> {
        let index = usize::try_from((code - 3) / 2).unwrap_or(0);
        match code {
            0 => Some(Self::Body),
            1 => Some(Self::Close),
            2 => Some(Self::Add),
            3.. if code % 2 == 1 => Some(Self::Node(index)),
            3.. => Some(Self::RemoveNode(index)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u32);

#[derive(Debug, Default)]
pub struct Keys(u32);

impl Keys {
    pub fn next(&mut self) -> Key {
        self.0 = self.0.wrapping_add(1);
        Key(self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleNode {
    pub key: Key,
    pub node: TradeRequirementNode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    Fixed,
    Allowed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleEditor {
    pub key: Option<Key>,
    pub title: Caption,
    pub removal: Removal,
    pub nodes: Vec<RuleNode>,
    hovered: Option<RulePart>,
    pressed: Option<RulePart>,
}

impl RuleEditor {
    pub fn new(title: Caption, removal: Removal) -> Self {
        Self { key: None, title, removal, nodes: Vec::new(), hovered: None, pressed: None }
    }

    pub fn load(&mut self, keys: &mut Keys, rule: &TradeRequirementRule) {
        self.key = Some(keys.next());
        self.nodes = rule.nodes.iter().map(|node| RuleNode { key: keys.next(), node: node.clone() }).collect();
    }

    pub fn rule(&self) -> TradeRequirementRule {
        TradeRequirementRule { nodes: self.nodes.iter().map(|n| n.node.clone()).collect() }
    }

    pub fn has_coins(&self) -> bool {
        self.nodes.iter().any(|n| n.node.kind == TRADE_REQUIREMENT_COIN)
    }

    pub fn hover(&mut self, code: Option<i32>) -> bool {
        let part = code.and_then(RulePart::of);
        std::mem::replace(&mut self.hovered, part) != part
    }

    pub fn press(&mut self, code: i32) {
        self.pressed = RulePart::of(code);
    }

    pub fn take_pressed(&mut self) -> Option<RulePart> {
        self.pressed.take()
    }

    pub fn shows_close(&self) -> bool {
        self.removal == Removal::Allowed && matches!(self.hovered, Some(RulePart::Body | RulePart::Close))
    }

    pub fn shows_remove(&self, index: usize) -> bool {
        matches!(self.hovered, Some(RulePart::Node(i) | RulePart::RemoveNode(i)) if i == index)
    }
}

pub fn rule_mut(form: &mut Form, id: ControlId) -> Option<&mut RuleEditor> {
    match form.control_mut(id)? {
        Control::Rule(rule) => Some(rule),
        _ => None,
    }
}

pub fn rule_ref(form: &Form, id: ControlId) -> Option<&RuleEditor> {
    match form.control(id)? {
        Control::Rule(rule) => Some(rule),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleList {
    pub add: ControlId,
    rules: Vec<ControlId>,
    count: usize,
}

impl RuleList {
    pub fn build(form: &mut Form) -> (Self, Block) {
        let rules: Vec<ControlId> = (0..MAX_RULES)
            .map(|i| {
                let title = Caption::Params { key: "wiredcontracts.payment_rule".into(), params: vec![("i", (i + 1).to_string())] };
                form.add(Control::Rule(Box::new(RuleEditor::new(title, if i == 0 { Removal::Fixed } else { Removal::Allowed }))))
            })
            .collect();
        let add = form.add(Control::Button(Caption::key("wiredcontracts.payment_add_more")));
        let items = rules.iter().copied().chain([add]).map(Block::Control).collect();
        let list = List::vertical(items).spaced(form.metrics().generic_vertical_spacing);
        (Self { add, rules, count: 0 }, Block::List(list))
    }

    pub fn load(&mut self, form: &mut Form, keys: &mut Keys, rules: &[TradeRequirementRule]) {
        let empty = [TradeRequirementRule::default()];
        let rules = if rules.is_empty() { &empty[..] } else { &rules[..rules.len().min(MAX_RULES)] };
        self.count = rules.len();
        for (id, rule) in self.rules.iter().zip(rules) {
            if let Some(editor) = rule_mut(form, *id) {
                editor.load(keys, rule);
            }
        }
        self.show(form);
    }

    pub fn add(&mut self, form: &mut Form, keys: &mut Keys) {
        let Some(id) = self.rules.get(self.count) else { return };
        if let Some(editor) = rule_mut(form, *id) {
            editor.load(keys, &TradeRequirementRule::default());
        }
        self.count += 1;
        self.show(form);
    }

    pub fn remove(&mut self, form: &mut Form, id: ControlId) {
        let Some(at) = self.rules[..self.count].iter().position(|r| *r == id) else { return };
        for pair in at..self.count - 1 {
            let moved = rule_ref(form, self.rules[pair + 1]).map(|r| (r.key, r.nodes.clone()));
            if let (Some(editor), Some((key, nodes))) = (rule_mut(form, self.rules[pair]), moved) {
                (editor.key, editor.nodes) = (key, nodes);
            }
        }
        self.count -= 1;
        if let Some(last) = rule_mut(form, self.rules[self.count]) {
            last.key = None;
            last.nodes.clear();
        }
        self.show(form);
    }

    fn show(&self, form: &mut Form) {
        for (i, id) in self.rules.iter().enumerate() {
            form.set_visible(*id, i < self.count);
        }
        form.set_section_disabled(self.add, self.count >= MAX_RULES);
    }

    pub fn rules(&self, form: &Form) -> Vec<TradeRequirementRule> {
        let shown = self.rules[..self.count].iter().filter_map(|id| rule_ref(form, *id));
        shown.map(RuleEditor::rule).filter(|r| !r.nodes.is_empty()).collect()
    }
}
