use proto::messages::{WiredDefinition, WiredVariable};
use ui::layout::Node;

use super::super::super::controls::TextInput;
use super::super::super::form::{
    AssetButton, Block, Caption, Checks, Control, ControlId, DetachedId, Form, HeaderOption, List, Text, keyed, section,
};
use super::super::super::input_sources::{MergedSource, SourceBase, SourceControl, has_advanced_sources};
use super::super::super::sources::{self, SourceTypes};
use super::super::super::value::{OPTION_LITERAL, ValueOrVariable};
use super::{Def, Logic, Request, checked, dropdown, dropdown_value, set_checked, set_dropdown, set_text, text};
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const CONDITIONS: usize = 3;
const CONDITION_PARAMS: usize = 7;
const CONDITION_WIDTH: i32 = 250;
const ID_LENGTH: usize = 32;
const ID_RESTRICT: &str = "a-zA-Z_0-9 ";
const TEXT_LENGTH: usize = 100;
const TEXT_TOOLTIP: &str = "wiredfurni.context_menu.text.tooltip";
const LIST_SPACING: i32 = 5;
const MODE_EXISTS: i32 = 0;
const MODE_ABSENT: i32 = 1;
const MODE_MATCHES: i32 = 2;
const COMPARISON_EQUAL: i32 = 1;
const COMPARISONS: [(i32, &str); 6] = [(0, "<"), (3, "<="), (1, "="), (4, "!="), (5, ">="), (2, ">")];
const RESTRICTIONS_START: usize = 43;
const VISIBLE_CLAIM: usize = 0;
const ENABLED_CLAIM: usize = 2;
const USER_SOURCE_CLAIMS: usize = 12;
const MENU_USER_SOURCE: i32 = 11;
const INVALID_ID: &str = "wiredfurni.error.context_menu.invalid_id";
const INVALID_TEXT: &str = "wiredfurni.error.context_menu.invalid_text";
const INVALID_PREDICATE: &str = "wiredfurni.error.context_menu.invalid_predicate";
const EDIT: &str = "wiredfurni.predicate.edit";
const FLOOR: i32 = 0;
const WALL: i32 = 1;
const USER: i32 = 0;
const PET: i32 = 1;
const BOT: i32 = 2;

fn targets_for(kind: i32) -> Vec<i32> {
    if kind == sources::USERS { vec![sources::GLOBAL, sources::USERS] } else { vec![sources::GLOBAL, sources::FURNI, sources::USERS] }
}

fn accepts(v: &WiredVariable) -> bool {
    !v.requires_execution_context
}

fn word_id(id: &str) -> bool {
    (1..=ID_LENGTH).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Condition {
    claimed: usize,
    frame: DetachedId,
    summary: ControlId,
    remove: ControlId,
    sources: ControlId,
    picker: ControlId,
    mode: ControlId,
    comparison: ControlId,
    value: ControlId,
    ok: ControlId,
    source: ControlId,
    attached: bool,
    enabled: bool,
    target: i32,
    targets: Vec<i32>,
}

impl Condition {
    fn build(form: &mut Form, claimed: usize, title: &str) -> (Self, Block) {
        let summary = form.add(Control::Button(Caption::key(EDIT)));
        let remove = form.add(Control::Asset(AssetButton { asset: "input_remove", tooltip: "wiredfurni.context_menu.conditions.remove" }));
        let row = Block::List(List::row(vec![Block::Control(summary), Block::Control(remove)]).keyed(summary));
        let picker = form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())));
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let modes = [(MODE_EXISTS, "exists"), (MODE_ABSENT, "absent"), (MODE_MATCHES, "matches")];
        let mode = dropdown(form, modes.iter().map(|&(id, k)| (id, Caption::key(format!("wiredfurni.predicate.{k}")))).collect());
        let comparison = dropdown(form, COMPARISONS.iter().map(|&(id, c)| (id, Caption::Raw(c.into()))).collect());
        let targets = targets_for(sources::FURNI);
        let value = ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::NoExecutionContext).with_targets(targets.clone(), false).with_source((claimed + 1, claimed + 1));
        let value = form.add(Control::Value(Box::new(value)));
        let ok = form.add(Control::Button(Caption::key("generic.ok")));
        let source = form.add(Control::Source(Box::new(SourceControl {
            base: SourceBase::Merged,
            id: claimed,
            source: MergedSource::new(claimed, claimed),
            selector: None,
            disabled: false,
        })));
        let Block::Section(mut choose) = section(
            Caption::key("wiredfurni.predicate.variable"),
            Block::List(List::vertical(vec![Block::Control(picker), Block::Control(source), Block::Control(mode), Block::Control(comparison)])),
        ) else {
            unreachable!()
        };
        choose.right.push(HeaderOption::SourceType(sources));
        let padded = Block::List(List::vertical(vec![Block::Spacer, Block::Section(choose)]).spaced(form.metrics().section_spacing));
        let value_block = keyed(section(Caption::key("wiredfurni.predicate.value"), Block::Control(value)), value);
        let frame = form.detach(Caption::key(title), CONDITION_WIDTH, vec![padded, value_block, Block::Control(ok)]);
        let condition = Self {
            claimed,
            frame,
            summary,
            remove,
            sources,
            picker,
            mode,
            comparison,
            value,
            ok,
            source,
            attached: false,
            enabled: false,
            target: sources::USERS,
            targets,
        };
        (condition, row)
    }

    fn init(&mut self, def: &Def, form: &mut Form, at: usize) {
        form.show_detached(self.frame, false);
        self.attached = has_advanced_sources(def.def);
        self.enabled = def.int(at) != 0;
        set_dropdown(form, self.mode, def.int(at + 1));
        self.target = def.int(at + 2);
        set_dropdown(form, self.comparison, def.int(at + 3));
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::NoExecutionContext, def.variable(self.claimed), self.target);
        }
        let targets = self.targets.clone();
        if let Some(v) = form.value_mut(self.value) {
            v.set_configured(targets);
            v.init(def.variables(), def.variable(self.claimed + 1), def.int(at + 6), def.int(at + 4), def.int(at + 5));
        }
        self.sync_selector(form);
        self.mode_changed(form, def.variables());
    }

    fn reset(&mut self, form: &mut Form, variables: &[WiredVariable]) {
        form.show_detached(self.frame, false);
        self.enabled = false;
        set_dropdown(form, self.mode, MODE_EXISTS);
        set_dropdown(form, self.comparison, COMPARISON_EQUAL);
        self.target = if self.targets.contains(&sources::USERS) { sources::USERS } else { self.targets[0] };
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(variables, PickFilter::NoExecutionContext, "", self.target);
        }
        if let Some(v) = form.value_mut(self.value) {
            v.init(variables, "", sources::GLOBAL, OPTION_LITERAL, 0);
        }
        self.sync_selector(form);
        self.mode_changed(form, variables);
    }

    fn retarget(&mut self, form: &mut Form, targets: &[i32]) {
        self.targets = targets.to_vec();
        if !self.targets.contains(&self.target) {
            self.target = self.targets[0];
        }
        if let Some(p) = form.variable_mut(self.picker) {
            let _ = p.set_target(self.target);
        }
        self.sync_selector(form);
        if let Some(v) = form.value_mut(self.value) {
            let target = v.target();
            v.set_configured(targets.to_vec());
            v.set_target(target);
        }
    }

    fn sync_selector(&self, form: &mut Form) {
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(self.targets.clone(), self.target);
        }
        form.set_visible(self.source, self.target >= 0);
    }

    fn matches(&self, form: &Form) -> bool {
        dropdown_value(form, self.mode) == MODE_MATCHES
    }

    fn mode_changed(&self, form: &mut Form, variables: &[WiredVariable]) {
        let matches = self.matches(form);
        form.set_visible(self.comparison, matches);
        form.set_visible(self.value, matches);
        self.summarize(form, variables);
    }

    fn selected<'a>(&self, form: &Form, variables: &'a [WiredVariable]) -> Option<&'a WiredVariable> {
        let id = form.variable(self.picker)?.selected_id();
        variables.iter().find(|v| v.id == id)
    }

    fn summarize(&self, form: &mut Form, variables: &[WiredVariable]) {
        let caption = match self.selected(form, variables) {
            None => Caption::key(EDIT),
            Some(variable) => {
                let mode = dropdown_value(form, self.mode);
                let tail = if mode == MODE_MATCHES {
                    let operand = match form.value(self.value) {
                        Some(v) if v.option() == OPTION_LITERAL => v.number_value().to_string(),
                        Some(v) => {
                            let id = v.selected_id();
                            variables.iter().find(|x| x.id == id).map_or_else(|| "?".to_string(), |x| x.name.clone())
                        }
                        None => "?".to_string(),
                    };
                    let comparison = COMPARISONS.iter().find(|(id, _)| *id == dropdown_value(form, self.comparison)).map_or("", |(_, c)| c);
                    Caption::Raw(format!("{comparison} {operand}"))
                } else {
                    let key = if mode == MODE_EXISTS { "exists" } else { "absent" };
                    Caption::key(format!("wiredfurni.predicate.{key}"))
                };
                Caption::Joined(vec![Caption::Raw(variable.name.clone()), tail])
            }
        };
        if let Some(Control::Button(c)) = form.control_mut(self.summary) {
            *c = caption;
        }
    }

    fn open(&self, form: &mut Form) {
        if self.attached {
            form.show_detached(self.frame, true);
        }
    }

    fn close(&self, form: &mut Form, variables: &[WiredVariable]) {
        form.show_detached(self.frame, false);
        self.summarize(form, variables);
    }

    fn int_params(&self, form: &Form) -> [i32; CONDITION_PARAMS] {
        let value = form.value(self.value);
        [
            i32::from(self.enabled),
            dropdown_value(form, self.mode),
            self.target,
            dropdown_value(form, self.comparison),
            value.map_or(OPTION_LITERAL, ValueOrVariable::option),
            value.map_or(0, ValueOrVariable::number_value),
            value_target(form, self),
        ]
    }

    fn variable_ids(&self, form: &Form) -> [String; 2] {
        let picked = form.variable(self.picker).map_or_else(|| crate::modules::game_wired::variables::NO_VARIABLE_ID.to_string(), VariablePicker::selected_id);
        let value = form.value(self.value).map_or_else(|| crate::modules::game_wired::variables::NO_VARIABLE_ID.to_string(), ValueOrVariable::selected_id);
        [picked, value]
    }

    fn validation_error(&self, form: &Form, variables: &[WiredVariable]) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let matches = self.matches(form);
        match self.selected(form, variables) {
            Some(v) if accepts(v) && (!matches || v.has_value) => {}
            _ => return Some(INVALID_PREDICATE.into()),
        }
        if !matches {
            return None;
        }
        form.value(self.value).and_then(ValueOrVariable::error).map(|e| e.key().0.to_string())
    }

    fn finalize(&self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
        if let Some(v) = form.value_mut(self.value) {
            v.finalize_selection(history);
        }
    }
}

fn value_target(form: &Form, condition: &Condition) -> i32 {
    form.value(condition.value).map_or(sources::GLOBAL, ValueOrVariable::target)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PredicateList {
    hint: &'static str,
    index: usize,
    rows: Vec<Condition>,
    add: ControlId,
}

impl PredicateList {
    fn build(form: &mut Form, claimed: usize, title: &'static str, hint: &'static str) -> Self {
        let mut rows = Vec::with_capacity(CONDITIONS);
        let mut items = vec![Block::Text(Text::multiline(Caption::key(hint)).colored(form.metrics().soft_text_color))];
        for r in 0..CONDITIONS {
            let (row, block) = Condition::build(form, claimed + r * 4, title);
            rows.push(row);
            items.push(block);
        }
        let add = form.add(Control::Button(Caption::key("wiredfurni.context_menu.conditions.add")));
        items.push(Block::Control(add));
        let Block::Section(mut s) = section(Caption::key(title), Block::List(List::vertical(items).spaced(LIST_SPACING))) else { unreachable!() };
        s.right.push(HeaderOption::Text(Caption::Raw(String::new())));
        let index = form.blocks.len();
        form.blocks.push(Block::Section(s));
        Self { hint, index, rows, add }
    }

    fn initialize(&mut self, def: &Def, form: &mut Form, claimed: usize) {
        for (r, row) in self.rows.iter_mut().enumerate() {
            row.init(def, form, 1 + (claimed / 2 + r * 2) * CONDITION_PARAMS);
        }
        self.refresh(form);
    }

    fn refresh(&self, form: &mut Form) {
        let count = self.rows.iter().filter(|r| r.enabled).count();
        for row in &self.rows {
            form.set_visible(row.summary, row.enabled);
        }
        form.set_visible(self.add, count < CONDITIONS);
        let hint = if count == 0 { self.hint } else { "wiredfurni.context_menu.conditions.all" };
        let counter = Caption::Params {
            key: "wiredfurni.context_menu.conditions.count".into(),
            params: vec![("count", count.to_string()), ("max", CONDITIONS.to_string())],
        };
        if let Some(Block::Section(s)) = form.blocks.get_mut(self.index) {
            s.right = vec![HeaderOption::Text(counter)];
            if let Block::List(l) = s.child.as_mut()
                && let Some(Block::Text(t)) = l.items.first_mut()
            {
                t.caption = Caption::key(hint);
            }
        }
    }

    fn retarget(&mut self, form: &mut Form, targets: &[i32]) {
        for row in &mut self.rows {
            row.retarget(form, targets);
        }
    }

    fn validation_error(&self, form: &Form, variables: &[WiredVariable]) -> Option<String> {
        self.rows.iter().find_map(|r| r.validation_error(form, variables))
    }

    fn changed(&mut self, form: &mut Form, control: ControlId, variables: &[WiredVariable]) -> bool {
        if control == self.add {
            if let Some(row) = self.rows.iter_mut().find(|r| !r.enabled) {
                row.reset(form, variables);
                row.enabled = true;
                row.open(form);
            }
            self.refresh(form);
            return true;
        }
        for row in &mut self.rows {
            if control == row.remove {
                row.reset(form, variables);
                self.refresh(form);
                return true;
            }
            if control == row.summary {
                row.open(form);
                return true;
            }
            if control == row.ok {
                row.close(form, variables);
                return true;
            }
            if control == row.sources {
                row.target = form.source_types(row.sources).map_or(row.target, |t| t.selected);
                form.set_visible(row.source, row.target >= 0);
                if let Some(p) = form.variable_mut(row.picker) {
                    let _ = p.set_target(row.target);
                }
                row.summarize(form, variables);
                return true;
            }
            if control == row.mode {
                row.mode_changed(form, variables);
                return true;
            }
            if [row.picker, row.comparison, row.value].contains(&control) {
                row.summarize(form, variables);
                return true;
            }
        }
        false
    }

    fn closed(&self, form: &mut Form, frame: DetachedId, variables: &[WiredVariable]) -> bool {
        match self.rows.iter().find(|r| r.frame == frame) {
            Some(row) => {
                row.close(form, variables);
                true
            }
            None => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Restrictions {
    furni: ControlId,
    users: ControlId,
    user_filter: ControlId,
    pet_filter: ControlId,
}

impl Restrictions {
    fn build(form: &mut Form) -> Self {
        let r = |k: &str| Caption::key(format!("wiredfurni.context_menu.restrictions.{k}"));
        let user_filter = dropdown(
            form,
            vec![(0, r("user.everyone")), (1, r("user.team")), (4, r("user.other_teams")), (2, r("user.others")), (3, r("user.me"))],
        );
        let pet_filter = dropdown(form, vec![(0, r("pet.all")), (1, r("pet.mine")), (2, r("pet.others"))]);
        let furni = form.add(Control::Checks(Checks::new(vec![(FLOOR, r("floor")), (WALL, r("wall"))])));
        let users = Checks::new(vec![(USER, r("user")), (PET, r("pet")), (BOT, r("bot"))])
            .with_beside(USER, Block::Control(user_filter))
            .with_beside(PET, Block::Control(pet_filter));
        let users = form.add(Control::Checks(users));
        form.blocks.push(keyed(section(r("furni"), Block::Control(furni)), furni));
        form.blocks.push(keyed(section(r("users"), Block::Control(users)), users));
        Self { furni, users, user_filter, pet_filter }
    }

    fn initialize(&self, def: &Def, form: &mut Form) {
        let at = RESTRICTIONS_START;
        set_checked(form, self.furni, FLOOR, def.int(at) != 0);
        set_checked(form, self.furni, WALL, def.int(at + 1) != 0);
        set_checked(form, self.users, USER, def.int(at + 2) != 0);
        set_checked(form, self.users, PET, def.int(at + 3) != 0);
        set_checked(form, self.users, BOT, def.int(at + 4) != 0);
        set_dropdown(form, self.user_filter, def.int(at + 5));
        set_dropdown(form, self.pet_filter, def.int(at + 6));
        self.show_users(form, def.int(0) == sources::USERS);
    }

    fn show_users(&self, form: &mut Form, users: bool) {
        form.set_visible(self.furni, !users);
        form.set_visible(self.users, users);
    }

    fn int_params(&self, form: &Form) -> [i32; 7] {
        [
            i32::from(checked(form, self.furni, FLOOR)),
            i32::from(checked(form, self.furni, WALL)),
            i32::from(checked(form, self.users, USER)),
            i32::from(checked(form, self.users, PET)),
            i32::from(checked(form, self.users, BOT)),
            dropdown_value(form, self.user_filter),
            dropdown_value(form, self.pet_filter),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuAddon {
    sources: ControlId,
    id: ControlId,
    text: ControlId,
    restrictions: Restrictions,
    visible: PredicateList,
    enabled: PredicateList,
    variables: Vec<WiredVariable>,
}

impl ContextMenuAddon {
    fn kind(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(sources::USERS, |t| t.selected)
    }

    fn condition(&self, id: usize) -> Option<&Condition> {
        let list = if id % 4 < 2 { &self.visible } else { &self.enabled };
        list.rows.get(id / 4)
    }

    fn retarget(&mut self, form: &mut Form) {
        let targets = targets_for(self.kind(form));
        self.visible.retarget(form, &targets);
        self.enabled.retarget(form, &targets);
    }

    fn summarize(&self, form: &mut Form) {
        for row in self.visible.rows.iter().chain(&self.enabled.rows) {
            row.summarize(form, &self.variables);
        }
    }
}

impl Logic for ContextMenuAddon {
    fn build(form: &mut Form) -> Self {
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let mut id = TextInput::new(ID_LENGTH);
        id.restrict = Some(ID_RESTRICT);
        let id = form.add(Control::Input(id));
        let mut button = TextInput::new(TEXT_LENGTH);
        button.tooltip = Some(TEXT_TOOLTIP.into());
        let text = form.add(Control::Input(button));
        form.blocks.push(section(Caption::key("wiredfurni.context_menu.id"), Block::Control(id)));
        form.blocks.push(section(Caption::key("wiredfurni.context_menu.text"), Block::Control(text)));
        let restrictions = Restrictions::build(form);
        let visible = PredicateList::build(form, VISIBLE_CLAIM, "wiredfurni.context_menu.visibility", "wiredfurni.context_menu.conditions.always_visible");
        let enabled = PredicateList::build(form, ENABLED_CLAIM, "wiredfurni.context_menu.enabled", "wiredfurni.context_menu.conditions.always_enabled");
        Self { sources, id, text, restrictions, visible, enabled, variables: Vec::new() }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.variables = def.variables().to_vec();
        let kind = def.int(0);
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![sources::FURNI, sources::USERS], kind);
        }
        let mut parts = def.string().splitn(2, '\t');
        set_text(form, self.id, parts.next().unwrap_or_default());
        set_text(form, self.text, parts.next().unwrap_or_default());
        let targets = targets_for(kind);
        for row in self.visible.rows.iter_mut().chain(&mut self.enabled.rows) {
            row.targets = targets.clone();
        }
        self.visible.initialize(def, form, VISIBLE_CLAIM);
        self.enabled.initialize(def, form, ENABLED_CLAIM);
        self.restrictions.initialize(def, form);
        self.retarget(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = vec![self.kind(form)];
        for t in 0..CONDITIONS {
            params.extend(self.visible.rows[t].int_params(form));
            params.extend(self.enabled.rows[t].int_params(form));
        }
        params.extend(self.restrictions.int_params(form));
        params
    }

    fn string_param(&self, form: &Form) -> String {
        format!("{}\t{}", text(form, self.id), text(form, self.text))
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let mut ids = Vec::with_capacity(CONDITIONS * 4);
        for t in 0..CONDITIONS {
            ids.extend(self.visible.rows[t].variable_ids(form));
            ids.extend(self.enabled.rows[t].variable_ids(form));
        }
        ids
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.id {
            let normalized = text(form, self.id).split(' ').collect::<Vec<_>>().join("_").to_lowercase();
            if text(form, self.id) != normalized {
                set_text(form, self.id, &normalized);
            }
            return Request::None;
        }
        if control == self.sources {
            self.retarget(form);
            self.restrictions.show_users(form, self.kind(form) == sources::USERS);
            self.summarize(form);
            return Request::None;
        }
        let variables = self.variables.clone();
        if !self.visible.changed(form, control, &variables) {
            self.enabled.changed(form, control, &variables);
        }
        Request::None
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.changed(form, control)
    }

    fn detached_closed(&mut self, form: &mut Form, detached: DetachedId) -> Request {
        if !self.visible.closed(form, detached, &self.variables) && !self.enabled.closed(form, detached, &self.variables) {
            form.show_detached(detached, false);
        }
        Request::None
    }

    fn header_sources(&self) -> Option<ControlId> {
        Some(self.sources)
    }

    fn adjust_sources(&self, form: &Form, def: &mut WiredDefinition) {
        let for_users = self.kind(form) == sources::USERS;
        let allowed: &[i32] = if for_users { &[0, MENU_USER_SOURCE] } else { &[0] };
        for list in def.input_sources.allowed_users.iter_mut().take(USER_SOURCE_CLAIMS) {
            if list != allowed {
                *list = allowed.to_vec();
            }
        }
        if for_users {
            return;
        }
        if def.user_sources.len() < USER_SOURCE_CLAIMS {
            def.user_sources.resize(USER_SOURCE_CLAIMS, 0);
        }
        def.user_sources[..USER_SOURCE_CLAIMS].fill(0);
    }

    fn merged_type(&self, form: &Form, id: usize) -> i32 {
        self.condition(id).map_or(sources::FURNI, |c| if id.is_multiple_of(2) { c.target } else { value_target(form, c) })
    }

    fn source_disabled(&self, form: &Form, _base: SourceBase, id: usize) -> bool {
        self.condition(id).is_none_or(|c| !c.enabled || (!id.is_multiple_of(2) && !c.matches(form)))
    }

    fn validate(&self, form: &Form) -> Option<String> {
        let id = text(form, self.id);
        let button = text(form, self.text);
        if !id.is_empty() && !word_id(&id) {
            return Some(INVALID_ID.into());
        }
        if (!id.is_empty() && button.trim().is_empty()) || button.chars().count() > TEXT_LENGTH || button.contains(['\t', '\r', '\n']) {
            return Some(INVALID_TEXT.into());
        }
        self.visible.validation_error(form, &self.variables).or_else(|| self.enabled.validation_error(form, &self.variables))
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        for row in self.visible.rows.iter().chain(&self.enabled.rows) {
            row.finalize(form, history);
        }
    }
}
