use proto::messages::WiredVariable;
use ui::layout::Node;

use super::input_sources::MergedSource;
use super::sources::{self, SourceTypes};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

pub const OPTION_LITERAL: i32 = 0;
pub const OPTION_VARIABLE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueError {
    Invalid,
    Ambiguous,
    VariableOrEmpty,
}

impl ValueError {
    pub fn key(self) -> (&'static str, &'static str) {
        match self {
            Self::Invalid => ("wiredfurni.params.variables.reference_value.invalid", "Enter a valid whole number or variable name."),
            Self::Ambiguous => ("wiredfurni.params.variables.reference_value.ambiguous", "More than one variable has this name."),
            Self::VariableOrEmpty => (
                "wiredfurni.params.variables.reference_value.variable_or_empty",
                "Select an available variable or leave this field empty.",
            ),
        }
    }
}

pub struct Init<'a> {
    pub variable_id: &'a str,
    pub target: i32,
    pub option: i32,
    pub literal: i32,
    pub primary: Option<i32>,
    pub same_holder: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accepts {
    #[default]
    NumberOrVariable,
    VariableOrEmpty,
}

#[derive(Debug, Clone)]
pub struct ValueOrVariable {
    pub picker: VariablePicker,
    pub targets: SourceTypes,
    pub source: Option<MergedSource>,
    filter: PickFilter,
    min: i32,
    max: i32,
    option: i32,
    literal: i32,
    selected: Option<WiredVariable>,
    text: String,
    valid: bool,
    ambiguous: bool,
    configured: Vec<i32>,
    legacy: Option<i32>,
    target: i32,
    independent: Option<i32>,
    primary: Option<i32>,
    same_holder_supported: bool,
    same_holder_selected: bool,
    same_holder_available: bool,
    on_target: bool,
    accepts: Accepts,
}

impl ValueOrVariable {
    pub fn new(min: i32, max: i32, filter: PickFilter) -> Self {
        Self {
            picker: VariablePicker::new(&Node::default(), 0).with_illumina_style(),
            targets: SourceTypes::default(),
            source: None,
            filter: PickFilter::Valued(Box::new(filter)),
            min,
            max,
            option: OPTION_LITERAL,
            literal: 0,
            selected: None,
            text: String::new(),
            valid: true,
            ambiguous: false,
            configured: Vec::new(),
            legacy: None,
            target: 0,
            independent: None,
            primary: None,
            same_holder_supported: false,
            same_holder_selected: false,
            same_holder_available: false,
            on_target: false,
            accepts: Accepts::default(),
        }
    }

    pub fn set_filter(&mut self, filter: PickFilter) {
        self.filter = PickFilter::Valued(Box::new(filter));
        self.picker.set_filter(self.filter.clone());
    }

    pub fn set_accepts(&mut self, accepts: Accepts) {
        self.accepts = accepts;
    }

    pub fn accepts(&self) -> Accepts {
        self.accepts
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn selected(&self) -> Option<&WiredVariable> {
        self.selected.as_ref()
    }

    fn drop_when_empty(&mut self) {
        if self.accepts == Accepts::VariableOrEmpty && self.text.is_empty() {
            self.selected = None;
            self.picker.select_silently(None);
        }
    }

    pub fn set_configured(&mut self, configured: Vec<i32>) {
        self.configured = configured;
    }

    pub fn with_targets(mut self, configured: Vec<i32>, same_holder: bool) -> Self {
        self.configured = configured;
        self.same_holder_supported = same_holder;
        self
    }

    pub fn with_source(mut self, (furni, users): (usize, usize)) -> Self {
        self.source = Some(MergedSource::new(furni, users));
        self
    }

    pub fn init(&mut self, all: &[WiredVariable], variable_id: &str, target: i32, option: i32, literal: i32) {
        self.init_with(all, Init { variable_id, target, option, literal, primary: None, same_holder: false });
    }

    pub fn init_with(&mut self, all: &[WiredVariable], init: Init) {
        let Init { variable_id, target, option, literal, primary, same_holder } = init;
        self.target = target;
        self.independent = Some(target);
        self.primary = primary;
        self.same_holder_selected = same_holder;
        self.on_target = false;
        self.option = if option == OPTION_VARIABLE { OPTION_VARIABLE } else { OPTION_LITERAL };
        self.literal = literal;
        self.ambiguous = false;
        self.reinitialize_target_options(target);
        self.picker.init(all, self.filter.clone(), variable_id, target);
        self.targets.select(target);
        self.selected = self.picker.selected();
        self.valid = self.option == OPTION_LITERAL || self.selected.as_ref().is_some_and(|v| self.filter.accepts(v));
        self.text = if self.option == OPTION_VARIABLE {
            self.selected.as_ref().map(|v| v.name.clone()).unwrap_or_default()
        } else {
            literal.to_string()
        };
        self.update_on_target();
        self.sync_target(self.target);
        self.selected = self.picker.selected();
    }

    pub fn option(&self) -> i32 {
        self.option
    }

    pub fn number_value(&self) -> i32 {
        self.literal
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn target(&self) -> i32 {
        self.target
    }

    pub fn reference_on_target(&self) -> bool {
        self.on_target
    }

    pub fn same_holder(&self) -> Option<(bool, bool)> {
        self.same_holder_supported.then_some((self.same_holder_selected, self.same_holder_available))
    }

    pub fn target_indicator(&self) -> Option<i32> {
        (self.option == OPTION_VARIABLE && self.targets.options.len() > 1).then_some(self.target)
    }

    pub fn selected_id(&self) -> String {
        self.picker.selected_id()
    }

    pub fn set_target(&mut self, target: i32) {
        if self.on_target {
            if let Some(primary) = self.primary {
                self.apply_target(primary, true);
            }
            return;
        }
        if self.target == target {
            self.sync_target(target);
            return;
        }
        self.independent = Some(target);
        self.apply_target(target, false);
        self.update_on_target();
    }

    pub fn set_primary_target(&mut self, primary: i32) {
        self.primary = Some(primary);
        self.update_on_target();
    }

    pub fn popup_target(&mut self, target: i32) -> bool {
        if self.on_target || target == self.targets.selected || !self.targets.options.contains(&target) {
            return false;
        }
        self.targets.selected = target;
        self.set_target(target);
        let _ = self.picker.set_target(target);
        let selected = self.picker.selected();
        self.picked(selected, false);
        true
    }

    pub fn toggle_same_holder(&mut self) {
        if !self.same_holder_supported || !self.same_holder_available {
            return;
        }
        self.same_holder_selected = !self.same_holder_selected;
        let selected = self.picker.selected();
        self.picked(selected, self.same_holder_selected);
    }

    fn primary_eligible(&self) -> bool {
        matches!(self.primary, Some(p) if p == sources::FURNI || p == sources::USERS)
    }

    fn update_on_target(&mut self) {
        if !self.same_holder_supported {
            return;
        }
        let was = self.on_target;
        let available = self.primary_eligible() && Some(self.target) == self.primary;
        let now = self.option == OPTION_VARIABLE && self.same_holder_selected && available;
        if now {
            if !was {
                self.independent = Some(self.target);
            }
            if let Some(primary) = self.primary {
                self.apply_target(primary, true);
            }
        } else if was && let Some(independent) = self.independent {
            self.apply_target(independent, true);
        }
        self.on_target = now;
        self.same_holder_available = available;
        self.targets.disabled = now;
    }

    fn apply_target(&mut self, target: i32, keep: bool) {
        if self.target == target {
            self.sync_target(target);
            return;
        }
        self.target = target;
        if keep {
            if self.targets.options.contains(&target) {
                self.sync_target(target);
            } else {
                self.reinitialize_preserving(target);
            }
        } else if self.legacy.is_some_and(|l| l != target) {
            self.legacy = None;
            self.reinit_targets(self.configured.clone(), target);
        } else {
            self.sync_target(target);
        }
        self.selected = self.picker.selected();
        if self.option == OPTION_VARIABLE {
            self.text = self.selected.as_ref().map(|v| v.name.clone()).unwrap_or_default();
            self.valid = self.selected.as_ref().is_some_and(|v| self.filter.accepts(v));
            self.ambiguous = false;
        }
    }

    fn reinitialize_preserving(&mut self, target: i32) {
        let mut options = self.configured.clone();
        self.legacy = None;
        if let Some(independent) = self.independent.filter(|i| !options.contains(i)) {
            options.push(independent);
            self.legacy = Some(independent);
        }
        if !options.contains(&target) {
            options.push(target);
            if self.legacy.is_none() {
                self.legacy = Some(target);
            }
        }
        self.reinit_targets(options, target);
    }

    fn reinitialize_target_options(&mut self, target: i32) {
        let mut options = self.configured.clone();
        self.legacy = None;
        if !options.contains(&target) {
            options.push(target);
            self.legacy = Some(target);
        }
        self.reinit_targets(options, target);
    }

    fn reinit_targets(&mut self, options: Vec<i32>, target: i32) {
        self.targets.reinit(options, target);
        self.targets.selected = target;
        let _ = self.picker.set_target(target);
    }

    fn sync_target(&mut self, target: i32) {
        self.targets.selected = target;
        let _ = self.picker.set_target(target);
    }

    pub fn typed(&mut self, text: &str) {
        self.ambiguous = false;
        if let Some(number) = numeric(text) {
            self.option = OPTION_LITERAL;
            self.valid = number.is_finite()
                && number == number.floor()
                && number >= f64::from(i32::MIN)
                && number <= f64::from(i32::MAX)
                && number >= f64::from(self.min)
                && number <= f64::from(self.max);
            if self.valid {
                self.literal = number as i32;
            }
        } else if text == "-" || text == "+" {
            self.option = OPTION_LITERAL;
            self.valid = false;
        } else {
            self.option = OPTION_VARIABLE;
            self.update_on_target();
            let lower = text.to_lowercase();
            let named: Vec<WiredVariable> = self.picker.eligible().filter(|v| v.name.to_lowercase() == lower).cloned().collect();
            self.ambiguous = named.len() > 1;
            self.valid = named.len() == 1;
            if let Some(v) = named.into_iter().next().filter(|_| self.valid) {
                self.selected = Some(v.clone());
                self.picker.select_silently(Some(v));
            }
        }
        if self.option == OPTION_LITERAL {
            self.update_on_target();
        }
        self.text = text.to_string();
        self.drop_when_empty();
    }

    pub fn picked(&mut self, variable: Option<WiredVariable>, chosen: bool) {
        self.selected = variable;
        if chosen {
            self.option = OPTION_VARIABLE;
        }
        self.update_on_target();
        if self.option == OPTION_VARIABLE {
            self.selected = self.picker.selected();
            self.text = self.selected.as_ref().map(|v| v.name.clone()).unwrap_or_default();
            self.valid = self.selected.as_ref().is_some_and(|v| self.filter.accepts(v));
            self.ambiguous = false;
        }
    }

    pub fn finalize_selection(&mut self, history: &mut History) -> String {
        self.drop_when_empty();
        let selected = self.picker.selected();
        self.picker.finalize(history);
        selected.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id)
    }

    pub fn error(&self) -> Option<ValueError> {
        let ok = self.valid && (self.option != OPTION_VARIABLE || self.selected.as_ref().is_some_and(|v| self.filter.accepts(v)));
        if self.accepts == Accepts::VariableOrEmpty {
            return (!self.text.is_empty() && !(ok && self.option == OPTION_VARIABLE)).then_some(ValueError::VariableOrEmpty);
        }
        match (ok, self.ambiguous) {
            (true, _) => None,
            (false, true) => Some(ValueError::Ambiguous),
            (false, false) => Some(ValueError::Invalid),
        }
    }
}

fn numeric(text: &str) -> Option<f64> {
    let digits = |s: &str, radix: u32| !s.is_empty() && s.chars().all(|c| c.is_digit(radix));
    let fold = |s: &str, radix: u32| s.chars().fold(0.0, |n, c| n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0)));
    if let Some(hex) = text.strip_prefix("0x").filter(|h| digits(h, 16)) {
        return Some(fold(hex, 16));
    }
    if let Some(bin) = text.strip_prefix("0b").filter(|b| digits(b, 2)) {
        return Some(fold(bin, 2));
    }
    let body = text.strip_prefix('-').unwrap_or(text);
    digits(body, 10).then(|| text.parse::<f64>().unwrap_or(f64::NAN))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_wired::variables::TARGET_GLOBAL;

    fn var(id: &str, name: &str) -> WiredVariable {
        WiredVariable { id: id.into(), name: name.into(), target: TARGET_GLOBAL, has_value: true, ..Default::default() }
    }

    fn field() -> ValueOrVariable {
        let mut v = ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::Any);
        v.init(&[var("1", "round"), var("2", "Score"), var("3", "score")], "", TARGET_GLOBAL, OPTION_LITERAL, 7);
        v
    }

    #[test]
    fn numbers_in_decimal_hex_and_binary_are_literals() {
        let mut v = field();
        assert_eq!(v.text(), "7");
        v.typed("0x1F");
        assert_eq!((v.option(), v.number_value(), v.error()), (OPTION_LITERAL, 31, None));
        v.typed("0b101");
        assert_eq!(v.number_value(), 5);
        v.typed("-12");
        assert_eq!(v.number_value(), -12);
        v.typed("99999999999");
        assert_eq!((v.number_value(), v.error()), (-12, Some(ValueError::Invalid)));
        v.typed("-");
        assert_eq!(v.error(), Some(ValueError::Invalid));
    }

    #[test]
    fn names_pick_a_single_variable_and_report_duplicates() {
        let mut v = field();
        v.typed("ROUND");
        assert_eq!((v.option(), v.error()), (OPTION_VARIABLE, None));
        assert_eq!(v.finalize_selection(&mut History::default()), "1");
        v.typed("score");
        assert_eq!(v.error(), Some(ValueError::Ambiguous));
        v.typed("nothing");
        assert_eq!(v.error(), Some(ValueError::Invalid));
    }

    #[test]
    fn a_variable_operand_starts_with_its_name() {
        let mut v = ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::Any);
        v.init(&[var("1", "round")], "1", TARGET_GLOBAL, OPTION_VARIABLE, 0);
        assert_eq!((v.text(), v.error()), ("round", None));
        v.init(&[var("1", "round")], "9", TARGET_GLOBAL, OPTION_VARIABLE, 0);
        assert_eq!(v.error(), Some(ValueError::Invalid));
    }
}
