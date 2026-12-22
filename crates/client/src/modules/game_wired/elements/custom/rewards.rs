use super::{Def, Logic, Request, checked, checks, number_value, radio_value, set_checked, set_number, set_radio, set_text, text};
use crate::modules::game_wired::controls::{NumberInput, TextInput};
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Form, HeaderOption, List, Radio, RadioItem, Text, section,
};

const MAX_REWARDS: usize = 20;
const DEFAULT_REWARDS: usize = 5;
const PARAMS: usize = 4;
const LIMIT_MAX: i32 = 1000;
const LIMIT_WIDTH: i32 = 60;
const INTERVAL_CHARS: usize = 4;
const INTERVAL_WIDTH: i32 = 60;
const CODE_CHARS: usize = 100;
const CODE_TOOLTIP: &str = "Product code or badge code";
const CHANCE_CHARS: usize = 3;
const CHANCE_WIDTH: i32 = 50;
const CHANCE_TOOLTIP: &str = "Chance to get this reward. Value should be a number between 1 and 100";
const DIGITS: &str = "0-9";
const WARNING_COLOR: u32 = 13_369_344;
const NO_LIMIT_WARNING: &str = "Reward limit not set. Make sure rewards are badges or non-tradeable items.";
const UNIQUE_INFO: &str = "If checked each reward will be given once to each user. Probabilities are not in use.";
const INTERVALS: [&str; 4] = ["Once", "1 / n Days", "1 / n Hours", "1 / n Mins"];
const ENTRY_SEPARATOR: char = ';';
const FIELD_SEPARATOR: char = ',';
const BADGE: &str = "0";
const PRODUCT: &str = "1";

fn raw(text: &str) -> Caption {
    Caption::Raw(text.into())
}

fn leading_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let value = digits[..end].parse::<i64>().ok()?;
    Some(if text.starts_with('-') { -value } else { value })
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() { Some(0.0) } else { text.parse().ok() }
}

fn digits_input(max_chars: usize, width: i32, tooltip: Option<&str>) -> TextInput {
    let mut input = TextInput::new(max_chars);
    input.width = Some(width);
    input.restrict = Some(DIGITS);
    input.tooltip = tooltip.map(str::to_string);
    input
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    badge: ControlId,
    code: ControlId,
    chance: ControlId,
}

impl Row {
    fn build(form: &mut Form) -> (Self, Block) {
        let badge = form.add(Control::Checks(Checks::bare()));
        let mut code = TextInput::new(CODE_CHARS);
        code.tooltip = Some(CODE_TOOLTIP.into());
        let code = form.add(Control::Input(code));
        let chance = form.add(Control::Input(digits_input(CHANCE_CHARS, CHANCE_WIDTH, Some(CHANCE_TOOLTIP))));
        let spacing = form.metrics().generic_horizontal_spacing;
        let line = List::line(vec![Block::Control(badge), Block::Control(code), Block::Control(chance)]).keyed(code).spaced(spacing);
        (Self { badge, code, chance }, Block::List(line))
    }

    fn load(&self, form: &mut Form, entry: &str) {
        let mut fields = entry.split(FIELD_SEPARATOR);
        set_checked(form, self.badge, 0, fields.next() == Some(BADGE));
        set_text(form, self.code, fields.next().unwrap_or_default());
        set_text(form, self.chance, fields.next().unwrap_or_default());
    }

    fn entry(&self, form: &Form) -> Option<String> {
        let code = text(form, self.code).replace([ENTRY_SEPARATOR, FIELD_SEPARATOR], "");
        if code.is_empty() {
            return None;
        }
        let kind = if checked(form, self.badge, 0) { BADGE } else { PRODUCT };
        let chance = number(&text(form, self.chance)).unwrap_or(0.0) as i32;
        Some(format!("{kind}{FIELD_SEPARATOR}{code}{FIELD_SEPARATOR}{chance}"))
    }

    fn problem(&self, form: &Form, unique: bool) -> Option<String> {
        let (code, chance) = (text(form, self.code), text(form, self.chance));
        if code.is_empty() && chance.is_empty() {
            return None;
        }
        for separator in [FIELD_SEPARATOR, ENTRY_SEPARATOR] {
            if code.find(separator).is_some_and(|at| at > 0) {
                return Some(format!("Product/badge codes must not contain '{separator}' characters."));
            }
        }
        if code.encode_utf16().count() > CODE_CHARS {
            return Some(format!("Product/badge codes cannot contain more than {CODE_CHARS} characters."));
        }
        let missing = |what: &str| Some(format!("Remember to define {what} for all rewards (fill all fields or leave all fields empty)."));
        if code.is_empty() {
            return missing("product/badge codes");
        }
        if unique {
            return None;
        }
        if chance.is_empty() {
            return missing("probabilities");
        }
        if number(&chance).is_none() {
            return Some("Make sure are probabilities are numbers.".into());
        }
        let in_range = leading_int(&chance).is_some_and(|c| (1..=100).contains(&c));
        (!in_range).then(|| "Make sure all probabilities are numbers between 1 and 100.".into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveReward {
    limited: ControlId,
    limit: ControlId,
    warning: ControlId,
    interval: ControlId,
    every: ControlId,
    unique: ControlId,
    chance_header: ControlId,
    rows: Vec<Row>,
    shown: usize,
    add: ControlId,
}

impl GiveReward {
    fn refresh(&self, form: &mut Form) {
        form.set_visible(self.warning, !checked(form, self.limited, 0));
        form.set_section_disabled(self.every, radio_value(form, self.interval) == 0);
        let unique = checked(form, self.unique, 0);
        form.set_section_disabled(self.chance_header, unique);
        for (i, row) in self.rows.iter().enumerate() {
            form.set_section_disabled(row.chance, unique);
            form.set_visible(row.code, i < self.shown);
        }
    }

    fn rewards(form: &mut Form) -> (Vec<Row>, ControlId, Block) {
        let chance_header = form.add(Control::Anchor);
        let chance_title = Text { key: Some(chance_header), ..Text::stretch(raw("Probability")) };
        let header = vec![
            Block::Text(Text::stretch(raw("Badge?"))),
            Block::Text(Text::overflow(raw("Product/Badge code"))),
            Block::Text(chance_title),
        ];
        let (rows, lines): (Vec<Row>, Vec<Block>) = (0..MAX_REWARDS).map(|_| Row::build(form)).unzip();
        let mut items = vec![Block::List(List::line(header))];
        items.extend(lines);
        let spacing = form.metrics().generic_vertical_spacing;
        (rows, chance_header, Block::List(List::vertical(items).spaced(spacing)))
    }
}

impl Logic for GiveReward {
    fn build(form: &mut Form) -> Self {
        let limit = form.add(Control::Number(NumberInput::new(1, 1, LIMIT_MAX, LIMIT_WIDTH, 0, false)));
        let limit_caption = Caption::Params { key: "wiredfurni.params.prizelimit".into(), params: vec![("amount", String::new())] };
        let limited = form.add(Control::Checks(Checks::new(vec![(0, limit_caption)]).with_beside(0, Block::Control(limit))));
        let warning = form.add(Control::Anchor);
        let warning_text = Text { key: Some(warning), ..Text::multiline(raw(NO_LIMIT_WARNING)).colored(WARNING_COLOR) };
        let limit_list = List::vertical(vec![Block::Control(limited), Block::Text(warning_text)]);
        let items = INTERVALS.iter().zip(0..).map(|(name, id)| RadioItem::text(id, raw(name))).collect();
        let interval = form.add(Control::Radio(Radio::grid(items, 2)));
        let mut every = digits_input(INTERVAL_CHARS, INTERVAL_WIDTH, None);
        every.set("1");
        let every = form.add(Control::Input(every));
        let spacing = form.metrics().generic_horizontal_spacing;
        let named = List::row(vec![Block::Text(Text::stretch(raw("n ="))), Block::Control(every)]).spaced(spacing).keyed(every);
        let interval_list = List::vertical(vec![Block::Control(interval), Block::List(named)]);
        let unique = checks(form, vec![(0, raw("Unique Rewards?"))]);
        if let Some(c) = form.checks_mut(unique) {
            c.under[0] = Some(Block::Text(Text::multiline(raw(UNIQUE_INFO))));
        }
        let (rows, chance_header, list) = Self::rewards(form);
        let add = form.add(Control::Link(raw("Add reward")));
        let mut rewards = section(raw("Rewards"), list);
        if let Block::Section(s) = &mut rewards {
            s.right.push(HeaderOption::Link(add));
        }
        form.blocks.extend([
            section(raw("Reward limit"), Block::List(limit_list)),
            section(raw("How often can a user be rewarded"), Block::List(interval_list)),
            section(raw("Unique Rewards"), Block::Control(unique)),
            rewards,
        ]);
        let element = Self { limited, limit, warning, interval, every, unique, chance_header, rows, shown: DEFAULT_REWARDS, add };
        element.refresh(form);
        element
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.interval, def.int(0));
        let repeats = radio_value(form, self.interval) > 0 && def.def.int_params.len() == PARAMS;
        set_text(form, self.every, &if repeats { def.int(3) } else { 1 }.to_string());
        set_checked(form, self.unique, 0, def.flag(1));
        let limit = def.int(2);
        if limit > 0 {
            set_number(form, self.limit, limit);
        }
        set_checked(form, self.limited, 0, limit > 0);
        self.shown = DEFAULT_REWARDS;
        let mut entries = def.string().split(ENTRY_SEPARATOR);
        for (i, row) in self.rows.iter().enumerate() {
            let entry = entries.next().unwrap_or_default();
            row.load(form, entry);
            if !entry.is_empty() {
                self.shown = self.shown.max(i + 1);
            }
        }
        self.refresh(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let limit = if checked(form, self.limited, 0) { number_value(form, self.limit) } else { 0 };
        let every = leading_int(&text(form, self.every)).and_then(|n| i32::try_from(n).ok()).filter(|n| *n >= 1).unwrap_or(1);
        vec![radio_value(form, self.interval), i32::from(checked(form, self.unique, 0)), limit, every]
    }

    fn string_param(&self, form: &Form) -> String {
        self.rows[..self.shown].iter().filter_map(|r| r.entry(form)).collect::<Vec<_>>().join(";")
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if [self.limited, self.interval, self.unique].contains(&control) {
            self.refresh(form);
        }
        Request::None
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.add {
            self.shown = (self.shown + 1).min(MAX_REWARDS);
            self.refresh(form);
        }
        Request::None
    }

    fn validate(&self, form: &Form) -> Option<String> {
        let unique = checked(form, self.unique, 0);
        let shown = &self.rows[..self.shown];
        if let Some(problem) = shown.iter().find_map(|r| r.problem(form, unique)) {
            return Some(problem);
        }
        let total: i64 = shown.iter().filter(|_| !unique).filter_map(|r| leading_int(&text(form, r.chance))).sum();
        (total > 100).then(|| format!("The sum of probabilities cannot exceed 100. You now have {total}."))
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{Specifics, WiredKind};

    use super::*;
    use crate::modules::game_wired::elements::tests::def;
    use crate::modules::game_wired::elements::{EditContext, Element, find};

    fn open(ints: &[i32], text: &str) -> (Element, Form) {
        let mut form = Form::default();
        let mut element = find(WiredKind::Action, 17).unwrap().build(&mut form);
        element.edit_start(&def(17, ints.to_vec(), text, Specifics::Action { delay_in_pulses: 0 }), EditContext::default(), &mut form);
        (element, form)
    }

    fn shown_codes(form: &Form) -> Vec<ControlId> {
        form.enabled_controls().into_iter().filter(|id| form.input(*id).is_some_and(|t| t.max_chars == CODE_CHARS)).collect()
    }

    #[test]
    fn rewards_round_trip_their_limits_and_entries() {
        for (ints, text) in [
            ([2, 0, 50, 12], "0,DEMO1,60;1,demo_chair,40"),
            ([0, 1, 0, 1], "1,demo_chair,0"),
            ([3, 0, 1000, 9999], "0,A,1;0,B,1;0,C,1;0,D,1;0,E,1;1,F,95"),
        ] {
            let (element, form) = open(&ints, text);
            assert_eq!((element.int_params(&form), element.string_param(&form)), (ints.to_vec(), text.to_string()));
            assert_eq!(element.validate(&form), None);
        }
    }

    #[test]
    fn five_rows_show_until_more_rewards_need_them() {
        let (mut element, mut form) = open(&[0, 0, 0, 1], "");
        assert_eq!(shown_codes(&form).len(), DEFAULT_REWARDS);
        let add = ControlId(form.controls.iter().position(|c| matches!(c, Control::Link(_))).unwrap());
        assert!(form.enabled_controls().contains(&add));
        for _ in 0..MAX_REWARDS {
            element.pressed(&mut form, add);
        }
        assert_eq!(shown_codes(&form).len(), MAX_REWARDS);
        let (_, form) = open(&[0, 0, 0, 1], &vec!["1,a,1"; 7].join(";"));
        assert_eq!(shown_codes(&form).len(), 7);
    }

    #[test]
    fn unique_rewards_and_single_ones_disable_their_unused_fields() {
        let digits =
            |form: &Form| form.enabled_controls().iter().filter(|id| form.input(**id).is_some_and(|t| t.restrict == Some(DIGITS))).count();
        let (_, form) = open(&[0, 1, 0, 1], "");
        assert_eq!(digits(&form), 0);
        let (_, form) = open(&[1, 0, 0, 3], "");
        assert_eq!(digits(&form), 1 + DEFAULT_REWARDS);
    }

    #[test]
    fn incomplete_or_excessive_rewards_are_refused() {
        let problem = |unique: i32, text: &str| {
            let (element, form) = open(&[0, unique, 0, 1], text);
            element.validate(&form).unwrap_or_default()
        };
        assert!(problem(0, "0,,5").starts_with("Remember to define product/badge codes"));
        assert!(problem(0, "0,A,").starts_with("Remember to define probabilities"));
        assert!(problem(0, "0,A,x").starts_with("Make sure are probabilities"));
        assert!(problem(0, "0,A,101").starts_with("Make sure all probabilities"));
        assert_eq!(problem(0, "0,A,60;1,B,41"), "The sum of probabilities cannot exceed 100. You now have 101.");
        assert_eq!(problem(1, "0,A,;1,B,"), "");
    }

    #[test]
    fn separators_never_reach_the_saved_text() {
        let (element, mut form) = open(&[0, 1, 0, 1], "0,A,0");
        let code = shown_codes(&form)[0];
        set_text(&mut form, code, ";a,b;");
        assert_eq!(element.string_param(&form), "0,ab,0");
        assert!(element.validate(&form).unwrap().contains("','"));
    }
}
