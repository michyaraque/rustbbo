mod condition;
mod predicates;
mod restrictions;

use proto::messages::{WiredDefinition, WiredVariable};

use self::condition::{Condition, targets_for, value_target};
use self::predicates::PredicateList;
use self::restrictions::Restrictions;
use super::{Def, Logic, Request, set_text, text};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, DetachedId, Form, section};
use crate::modules::game_wired::input_sources::SourceBase;
use crate::modules::game_wired::sources::{self, SourceTypes};
use crate::modules::game_wired::varpick::History;

const CONDITIONS: usize = 3;
const ID_LENGTH: usize = 32;
const ID_RESTRICT: &str = "a-zA-Z_0-9 ";
const TEXT_LENGTH: usize = 100;
const TEXT_TOOLTIP: &str = "wiredfurni.context_menu.text.tooltip";
const VISIBLE_CLAIM: usize = 0;
const ENABLED_CLAIM: usize = 2;
const USER_SOURCE_CLAIMS: usize = 12;
const MENU_USER_SOURCE: i32 = 11;
const INVALID_ID: &str = "wiredfurni.error.context_menu.invalid_id";
const INVALID_TEXT: &str = "wiredfurni.error.context_menu.invalid_text";

fn word_id(id: &str) -> bool {
    (1..=ID_LENGTH).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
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
        let visible = PredicateList::build(
            form,
            VISIBLE_CLAIM,
            "wiredfurni.context_menu.visibility",
            "wiredfurni.context_menu.conditions.always_visible",
        );
        let enabled = PredicateList::build(
            form,
            ENABLED_CLAIM,
            "wiredfurni.context_menu.enabled",
            "wiredfurni.context_menu.conditions.always_enabled",
        );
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
