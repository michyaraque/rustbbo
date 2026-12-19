use proto::messages::WiredVariable;
use ui::layout::Node;

use crate::wired_variables::NO_VARIABLE_ID;
use crate::wired_varpick::{History, PickFilter, VariablePicker};

pub const OPTION_LITERAL: i32 = 0;
pub const OPTION_VARIABLE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueError {
    Invalid,
    Ambiguous,
}

impl ValueError {
    pub fn key(self) -> (&'static str, &'static str) {
        match self {
            Self::Invalid => ("wiredfurni.params.variables.reference_value.invalid", "Enter a valid whole number or variable name."),
            Self::Ambiguous => ("wiredfurni.params.variables.reference_value.ambiguous", "More than one variable has this name."),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValueOrVariable {
    pub picker: VariablePicker,
    filter: PickFilter,
    min: i32,
    max: i32,
    option: i32,
    literal: i32,
    selected: Option<WiredVariable>,
    text: String,
    valid: bool,
    ambiguous: bool,
}

impl ValueOrVariable {
    pub fn new(min: i32, max: i32, filter: PickFilter) -> Self {
        Self {
            picker: VariablePicker::new(&Node::default(), 0).with_illumina_style(),
            filter: PickFilter::Valued(Box::new(filter)),
            min,
            max,
            option: OPTION_LITERAL,
            literal: 0,
            selected: None,
            text: String::new(),
            valid: true,
            ambiguous: false,
        }
    }

    pub fn init(&mut self, all: &[WiredVariable], variable_id: &str, target: i32, option: i32, literal: i32) {
        self.option = if option == OPTION_VARIABLE { OPTION_VARIABLE } else { OPTION_LITERAL };
        self.literal = literal;
        self.ambiguous = false;
        self.picker.init(all, self.filter.clone(), variable_id, target);
        self.selected = self.picker.selected();
        self.valid = self.option == OPTION_LITERAL || self.selected.as_ref().is_some_and(|v| self.filter.accepts(v));
        self.text = if self.option == OPTION_VARIABLE {
            self.selected.as_ref().map(|v| v.name.clone()).unwrap_or_default()
        } else {
            literal.to_string()
        };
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
            let lower = text.to_lowercase();
            let named: Vec<WiredVariable> = self.picker.eligible().filter(|v| v.name.to_lowercase() == lower).cloned().collect();
            self.ambiguous = named.len() > 1;
            self.valid = named.len() == 1;
            if let Some(v) = named.into_iter().next().filter(|_| self.valid) {
                self.selected = Some(v.clone());
                self.picker.select_silently(Some(v));
            }
        }
        self.text = text.to_string();
    }

    pub fn picked(&mut self, variable: Option<WiredVariable>, chosen: bool) {
        self.selected = variable;
        if chosen {
            self.option = OPTION_VARIABLE;
        }
        if self.option == OPTION_VARIABLE {
            self.selected = self.picker.selected();
            self.text = self.selected.as_ref().map(|v| v.name.clone()).unwrap_or_default();
            self.valid = self.selected.as_ref().is_some_and(|v| self.filter.accepts(v));
            self.ambiguous = false;
        }
    }

    pub fn finalize_selection(&mut self, history: &mut History) -> String {
        let selected = self.picker.selected();
        self.picker.finalize(history);
        selected.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id)
    }

    pub fn error(&self) -> Option<ValueError> {
        let ok = self.valid && (self.option != OPTION_VARIABLE || self.selected.as_ref().is_some_and(|v| self.filter.accepts(v)));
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
    use crate::wired_variables::TARGET_GLOBAL;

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
