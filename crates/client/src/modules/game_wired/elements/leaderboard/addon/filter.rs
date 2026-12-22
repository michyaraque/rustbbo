use proto::messages::WiredVariable;

use super::super::config::{Filter, NULL_VARIABLE_ID, OPERAND_LITERAL, OPERAND_VARIABLE};
use super::{Addon, checked, is_null, set_check};
use crate::modules::game_wired::form::Form;
use crate::modules::game_wired::value::{OPTION_LITERAL, OPTION_VARIABLE};
use crate::modules::game_wired::variables::{NO_VARIABLE_ID, TARGET_GLOBAL, TARGET_USER};
use crate::modules::game_wired::varpick::{PickFilter, VariablePicker};

impl Addon {
    pub(super) fn init_filter(&mut self, form: &mut Form, filter: &Filter) {
        set_check(form, self.ids.filter, filter.enabled);
        set_check(form, self.ids.compare, filter.comparison);
        let literal = self.literal_for_form(&filter.literal);
        let all = self.variables.as_deref().unwrap_or(&[]);
        if let Some(p) = form.variable_mut(self.ids.filter_variable) {
            p.init(all, PickFilter::LeaderboardFilter, &filter.variable_id, TARGET_USER);
        }
        let option = if filter.operand == OPERAND_VARIABLE { OPTION_VARIABLE } else { OPTION_LITERAL };
        if let Some(v) = form.value_mut(self.ids.operand) {
            v.init(all, &filter.operand_variable_id, TARGET_GLOBAL, option, literal);
        }
        self.refresh_filter_state(form);
    }

    fn literal_for_form(&mut self, literal: &str) -> i32 {
        if literal.is_empty() {
            return 0;
        }
        let n = literal.trim().parse::<f64>().unwrap_or(f64::NAN);
        if n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
            self.invalid = true;
            return 0;
        }
        if n.is_finite() { n.trunc() as i32 } else { 0 }
    }

    fn has_eligible_filter_variable(&self) -> bool {
        self.variables.iter().flatten().any(|v| v.target == TARGET_USER && PickFilter::LeaderboardFilter.accepts(v))
    }

    pub(super) fn filter_selection(&self, form: &mut Form) -> Option<WiredVariable> {
        form.variable_mut(self.ids.filter_variable).and_then(VariablePicker::selected)
    }

    pub(super) fn refresh_filter_state(&mut self, form: &mut Form) {
        let enabled = checked(form, self.ids.filter);
        let eligible = self.has_eligible_filter_variable();
        let has_value = self.filter_selection(form).is_some_and(|v| v.has_value);
        let compare = checked(form, self.ids.compare);
        if let Some(c) = form.checks_mut(self.ids.filter) {
            c.set_disabled(0, !enabled && !eligible);
        }
        if let Some(c) = form.checks_mut(self.ids.compare) {
            c.set_disabled(0, !enabled || (!compare && !has_value));
        }
    }

    pub(super) fn sync_filter(&mut self, form: &mut Form, explicit: Option<String>) {
        let selected = self.filter_selection(form);
        let operand = form.value_mut(self.ids.operand).map(|v| (v.option(), v.picker.selected(), v.number_value()));
        let (enabled, compare) = (checked(form, self.ids.filter), checked(form, self.ids.compare));
        let Some(config) = self.config.as_mut() else { return };
        if !enabled {
            config.filter = Filter::disabled();
            return;
        }
        let variable_id = canonical(explicit.unwrap_or_else(|| {
            let id = selected.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id);
            if is_null(&id) && !is_null(&config.filter.variable_id) { config.filter.variable_id.clone() } else { id }
        }));
        let mut filter = Filter { enabled: true, variable_id, ..Filter::disabled() };
        if compare && let Some((option, variable, literal)) = operand {
            filter.comparison = true;
            if option == OPTION_VARIABLE {
                filter.operand = OPERAND_VARIABLE;
                filter.operand_variable_id = canonical(variable.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id));
            } else {
                filter.operand = OPERAND_LITERAL;
                filter.literal = literal.to_string();
            }
        }
        config.filter = filter;
    }
}

fn canonical(id: String) -> String {
    if is_null(&id) { NULL_VARIABLE_ID.to_string() } else { id }
}
