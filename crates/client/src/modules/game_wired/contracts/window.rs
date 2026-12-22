use proto::messages::{
    CONTRACT_PAYMENT_REQUIREMENTS, ContractTerms, TradeRequirementNode, TradeRequirementRule, TradeRulesDefinition, WiredContract,
};

use super::NAME;
use super::rules::{Key, Keys, MAX_NODES, Removal, RuleEditor, RuleList, RuleNode, RulePart, rule_mut, rule_ref};
use crate::host::Ctx;
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Radio, collapsible, keyed, section,
};
use crate::modules::game_wired::form_window::FormWindow;
use crate::modules::game_wired::style::StyleKind;

const FIELD: &str = "contract";
const WIDTH: i32 = 262;
const LAYOUT_TYPES: [&str; 2] = ["generic", "games"];
const RECEIVE_CHARS: usize = 60;
const REWARD_TEXT_HEIGHT: i32 = 52;
const REWARD_TEXT_LINES: usize = 3;
const REWARD_TEXT_CHARS: usize = 200;
const REWARD_TEXT_HINT: &str = "wiredcontracts.reward_contract.reward_popup.text.tooltip";
const EARNINGS_CATEGORIES: [i32; 2] = [11, 13];

fn key(name: &str) -> Caption {
    Caption::key(format!("wiredcontracts.{name}"))
}

fn choices(form: &mut Form, options: Vec<(i32, Caption)>) -> ControlId {
    let mut dropdown = Dropdown::new(DropdownWidth::Flexible);
    dropdown.reinit(options.into_iter().map(|(id, caption)| DropdownOption::new(id, caption)).collect(), -1);
    form.add(Control::Dropdown(dropdown))
}

fn choose(form: &mut Form, id: ControlId, option: i32) {
    if let Some(d) = form.dropdown_mut(id) {
        let options = std::mem::take(&mut d.options);
        d.reinit(options, option);
    }
}

fn chosen(form: &Form, id: ControlId) -> i32 {
    form.dropdown(id).map_or(-1, |d| d.selected)
}

fn collapsed(form: &mut Form, title: Caption, child: Block) -> Block {
    let open = form.add(Control::Expand(false));
    collapsible(title, child, open)
}

fn reward_rule(form: &mut Form) -> (ControlId, Block) {
    let rule = form.add(Control::Rule(Box::new(RuleEditor::new(key("reward_rule"), Removal::Fixed))));
    (rule, section(key("reward_requirements"), Block::Control(rule)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractKind {
    Payment,
    Trade,
    Reward,
}

impl ContractKind {
    pub fn of(contract: &WiredContract) -> Option<Self> {
        let TradeRulesDefinition { you_give, you_get } = &contract.definition;
        match contract.terms {
            ContractTerms::Payment { .. } if you_give.is_some() => Some(Self::Payment),
            ContractTerms::Trade if you_give.is_some() && you_get.is_some() => Some(Self::Trade),
            ContractTerms::Reward { .. } if you_get.is_some() => Some(Self::Reward),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
enum Parts {
    Payment { mode: ControlId, text: ControlId, requirements: ControlId, rules: RuleList, layout: ControlId },
    Trade { rules: RuleList, reward: ControlId },
    Reward { reward: ControlId, text: ControlId, show: ControlId, category: ControlId },
}

impl Parts {
    fn payment(form: &mut Form) -> (Self, Vec<Block>) {
        let mode = form.add(Control::Radio(Radio::new(vec![(0, key("payment_contract.mode.0")), (1, key("payment_contract.mode.1"))])));
        let text = form.add(Control::Input(TextInput::new(RECEIVE_CHARS)));
        let requirements = form.add(Control::Anchor);
        let (rules, list) = RuleList::build(form);
        let layout = choices(form, (0..2).map(|i| (i, key(&format!("payment_contract.layout_type.{i}")))).collect());
        let blocks = vec![
            section(key("payment_contract.mode"), Block::Control(mode)),
            section(key("payment_contract.receive_text"), Block::Control(text)),
            keyed(section(key("payment_requirements"), list), requirements),
            collapsed(form, key("payment_contract.layout_type"), Block::Control(layout)),
        ];
        (Self::Payment { mode, text, requirements, rules, layout }, blocks)
    }

    fn trade(form: &mut Form) -> (Self, Vec<Block>) {
        let (rules, list) = RuleList::build(form);
        let (reward, block) = reward_rule(form);
        (Self::Trade { rules, reward }, vec![section(key("payment_requirements"), list), block])
    }

    fn reward(form: &mut Form) -> (Self, Vec<Block>) {
        let (reward, rule) = reward_rule(form);
        let mut area = TextInput::new(REWARD_TEXT_CHARS);
        area.area = Some(REWARD_TEXT_HEIGHT);
        area.max_lines = REWARD_TEXT_LINES;
        area.placeholder = Some(REWARD_TEXT_HINT.into());
        let text = form.add(Control::Input(area));
        let show = form.add(Control::Checks(Checks::new(vec![(0, key("reward_contract.reward_popup.show_by_default"))])));
        let popup = Block::List(List::vertical(vec![Block::Control(text), Block::Control(show)]));
        let categories = EARNINGS_CATEGORIES.map(|c| (c, Caption::params(format!("earnings_category.{c}"))));
        let category = choices(form, categories.to_vec());
        let blocks = vec![
            rule,
            section(key("reward_contract.reward_popup"), popup),
            collapsed(form, key("reward_contract.earnings_category"), Block::Control(category)),
        ];
        (Self::Reward { reward, text, show, category }, blocks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleRequest {
    Add(Key),
    Edit(Key, TradeRequirementNode),
}

pub struct ContractWindow {
    pub window: FormWindow,
    pub kind: ContractKind,
    id: i32,
    parts: Parts,
}

impl ContractWindow {
    pub fn new(kind: ContractKind) -> Self {
        let mut form = Form::styled(StyleKind::Ubuntu);
        let (title, (parts, mut blocks)) = match kind {
            ContractKind::Payment => ("payment_contract.title", Parts::payment(&mut form)),
            ContractKind::Trade => ("trade_contract.title", Parts::trade(&mut form)),
            ContractKind::Reward => ("reward_contract.title", Parts::reward(&mut form)),
        };
        blocks.push(Block::Footer { save_disabled: false });
        form.blocks = blocks;
        let mut window = FormWindow::new(form, (NAME, FIELD), WIDTH, None);
        window.title = key(title);
        Self { window, kind, id: 0, parts }
    }

    pub fn load(&mut self, keys: &mut Keys, contract: &WiredContract, can_write: bool) {
        self.id = contract.id;
        let form = &mut self.window.form;
        let you_give = contract.definition.you_give.as_deref().unwrap_or_default();
        let empty = TradeRequirementRule::default();
        let you_get = contract.definition.you_get.as_ref().unwrap_or(&empty);
        match (&mut self.parts, &contract.terms) {
            (Parts::Payment { mode, text, rules, layout, .. }, ContractTerms::Payment { mode: paid, receive_text, layout_type }) => {
                if let Some(radio) = form.radio_mut(*mode) {
                    radio.select(i32::from(*paid));
                }
                if let Some(input) = form.input_mut(*text) {
                    input.set(receive_text);
                }
                let layout_index = LAYOUT_TYPES.iter().position(|l| l == layout_type).map_or(-1, |i| i as i32);
                choose(form, *layout, layout_index);
                rules.load(form, keys, you_give);
            }
            (Parts::Trade { rules, reward }, ContractTerms::Trade) => {
                rules.load(form, keys, you_give);
                if let Some(rule) = rule_mut(form, *reward) {
                    rule.load(keys, you_get);
                }
            }
            (Parts::Reward { reward, text, show, category }, ContractTerms::Reward { category: stored, show_dialog, text: message }) => {
                if let Some(rule) = rule_mut(form, *reward) {
                    rule.load(keys, you_get);
                }
                if let Some(checks) = form.checks_mut(*show) {
                    checks.set(0, *show_dialog);
                }
                choose(form, *category, i32::from(*stored));
                if let Some(input) = form.input_mut(*text) {
                    input.set_area(message);
                }
            }
            _ => {}
        }
        for block in &mut form.blocks {
            if let Block::Footer { save_disabled } = block {
                *save_disabled = !can_write;
            }
        }
        self.sync();
    }

    pub fn sync(&mut self) {
        let form = &mut self.window.form;
        match &self.parts {
            Parts::Payment { mode, requirements, .. } => {
                let needed = form.radio(*mode).is_some_and(|r| r.selected == i32::from(CONTRACT_PAYMENT_REQUIREMENTS));
                form.set_section_disabled(*requirements, !needed);
            }
            Parts::Reward { reward, category, .. } => {
                let coins = rule_ref(form, *reward).is_some_and(RuleEditor::has_coins);
                form.set_section_disabled(*category, !coins);
            }
            Parts::Trade { .. } => {}
        }
        self.window.refresh();
    }

    pub fn contract(&self) -> WiredContract {
        let form = &self.window.form;
        let rule = |id: ControlId| rule_ref(form, id).map(RuleEditor::rule);
        let text = |id: ControlId| form.input(id).map(TextInput::area_text).unwrap_or_default();
        let (definition, terms) = match &self.parts {
            Parts::Payment { mode, text: receive, rules, layout, .. } => {
                let mode = form.radio(*mode).map_or(0, |r| r.selected as i16);
                let layout = usize::try_from(chosen(form, *layout)).ok().and_then(|i| LAYOUT_TYPES.get(i)).unwrap_or(&LAYOUT_TYPES[0]);
                let definition = TradeRulesDefinition { you_give: Some(rules.rules(form)), you_get: None };
                (definition, ContractTerms::Payment { mode, receive_text: text(*receive), layout_type: layout.to_string() })
            }
            Parts::Trade { rules, reward } => {
                (TradeRulesDefinition { you_give: Some(rules.rules(form)), you_get: rule(*reward) }, ContractTerms::Trade)
            }
            Parts::Reward { reward, text: message, show, category } => {
                let terms = ContractTerms::Reward {
                    category: chosen(form, *category) as i16,
                    show_dialog: form.checks(*show).is_some_and(|c| c.get(0)),
                    text: text(*message),
                };
                (TradeRulesDefinition { you_give: None, you_get: rule(*reward) }, terms)
            }
        };
        WiredContract { id: self.id, definition, terms }
    }

    fn rule_list(&mut self) -> Option<(&mut RuleList, &mut Form)> {
        match &mut self.parts {
            Parts::Payment { rules, .. } | Parts::Trade { rules, .. } => Some((rules, &mut self.window.form)),
            Parts::Reward { .. } => None,
        }
    }

    pub fn pressed(&mut self, keys: &mut Keys, control: ControlId) -> Option<RuleRequest> {
        if let Some((rules, form)) = self.rule_list().filter(|(rules, _)| rules.add == control) {
            rules.add(form, keys);
            self.sync();
            return None;
        }
        let rule = rule_mut(&mut self.window.form, control)?;
        match rule.take_pressed()? {
            RulePart::Add => return rule.key.map(RuleRequest::Add),
            RulePart::Node(i) => return rule.nodes.get(i).map(|n| RuleRequest::Edit(n.key, n.node.clone())),
            RulePart::RemoveNode(i) if i < rule.nodes.len() => {
                rule.nodes.remove(i);
            }
            RulePart::Close => {
                if let Some((rules, form)) = self.rule_list() {
                    rules.remove(form, control);
                }
            }
            RulePart::RemoveNode(_) | RulePart::Body => {}
        }
        self.sync();
        None
    }

    fn editors(&mut self) -> impl Iterator<Item = &mut RuleEditor> {
        self.window.form.controls.iter_mut().filter_map(|c| match c {
            Control::Rule(rule) => Some(rule.as_mut()),
            _ => None,
        })
    }

    pub fn add_node(&mut self, keys: &mut Keys, rule: Key, node: TradeRequirementNode) {
        if let Some(editor) = self.editors().find(|r| r.key == Some(rule) && r.nodes.len() < MAX_NODES) {
            editor.nodes.push(RuleNode { key: keys.next(), node });
        }
        self.sync();
    }

    pub fn update_node(&mut self, key: Key, node: TradeRequirementNode) {
        if let Some(edited) = self.editors().flat_map(|r| &mut r.nodes).find(|n| n.key == key) {
            edited.node = node;
        }
        self.sync();
    }

    pub fn hide(&mut self, ctx: &mut Ctx) -> Option<(i32, i32)> {
        let origin = self.window.window().map(|w| w.origin);
        self.window.hide(ctx);
        origin
    }
}
