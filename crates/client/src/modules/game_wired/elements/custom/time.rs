use super::super::super::controls::NumberInput;
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Radio, RadioItem, Text, section};
use super::{Def, Logic, checked, dropdown, dropdown_value, number, number_value, p, radio_value, set_checked, set_number, set_radio};

const SKIP: i32 = 0;
const EXACT: i32 = 1;
const RANGE: i32 = 2;
const DEFAULT_TIMEZONE: &str = "UTC";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RangeFilter {
    radio: ControlId,
    exact: ControlId,
    min: ControlId,
    max: ControlId,
    default: i32,
}

impl RangeFilter {
    fn build(form: &mut Form, default: i32, range: (i32, i32), width: i32) -> Self {
        let field = |form: &mut Form| number(form, NumberInput::new(default, range.0, range.1, width, 0, false));
        let (exact, min, max) = (field(form), field(form), field(form));
        let dash = Block::Text(Text::stretch(Caption::Raw("-".into())));
        let mut exact_item = RadioItem::text(EXACT, p("time.exact"));
        exact_item.beside = Some(Block::Control(exact));
        let mut range_item = RadioItem::text(RANGE, p("time.range"));
        range_item.beside = Some(Block::List(List::row(vec![Block::Control(min), dash, Block::Control(max)])));
        let radio = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(SKIP, p("time.skip")), exact_item, range_item], 1)));
        Self { radio, exact, min, max, default }
    }

    fn apply(&self, form: &mut Form, used: bool, min: i32, max: i32) {
        let d = self.default;
        let (mode, exact, low, high) = match (used, min == max) {
            (false, _) => (SKIP, d, d, d),
            (true, true) => (EXACT, min, d, d),
            (true, false) => (RANGE, d, min, max),
        };
        set_radio(form, self.radio, mode);
        set_number(form, self.exact, exact);
        set_number(form, self.min, low);
        set_number(form, self.max, high);
    }

    fn filter(&self, form: &Form) -> (bool, i32, i32) {
        match radio_value(form, self.radio) {
            SKIP => (false, self.default, self.default),
            EXACT => (true, number_value(form, self.exact), number_value(form, self.exact)),
            _ => (true, number_value(form, self.min), number_value(form, self.max)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Timezone {
    dropdown: ControlId,
    values: Vec<String>,
}

impl Timezone {
    fn build(form: &mut Form) -> (Self, Block) {
        let dropdown = dropdown(form, Vec::new());
        (Self { dropdown, values: Vec::new() }, section(p("time.timezone_selection"), Block::Control(dropdown)))
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let current = if def.string().is_empty() { def.context.last_timezone } else { def.string() };
        let configured: Vec<&str> = if def.context.timezones.is_empty() { vec![DEFAULT_TIMEZONE] } else { def.context.timezones.split(',').collect() };
        self.values = Some(current).filter(|c| !c.is_empty()).into_iter().chain(configured.into_iter().filter(|z| *z != current)).map(str::to_string).collect();
        let options = self.values.iter().enumerate().map(|(i, z)| super::super::super::form::DropdownOption::new(i as i32, Caption::Raw(z.clone()))).collect();
        if let Some(d) = form.dropdown_mut(self.dropdown) {
            d.reinit(options, if self.values.is_empty() { -1 } else { 0 });
        }
        form.set_visible(self.dropdown, self.values.len() > 1);
    }

    fn value(&self, form: &Form) -> String {
        usize::try_from(dropdown_value(form, self.dropdown)).ok().and_then(|i| self.values.get(i)).cloned().unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeMatches {
    hour: RangeFilter,
    minute: RangeFilter,
    second: RangeFilter,
    timezone: Timezone,
}

impl Logic for TimeMatches {
    fn build(form: &mut Form) -> Self {
        let hour = RangeFilter::build(form, 0, (0, 23), 25);
        let minute = RangeFilter::build(form, 0, (0, 59), 25);
        let second = RangeFilter::build(form, 0, (0, 59), 25);
        let (timezone, zone_block) = Timezone::build(form);
        form.blocks.extend([
            section(p("time.hour_selection"), Block::Control(hour.radio)),
            section(p("time.minute_selection"), Block::Control(minute.radio)),
            section(p("time.second_selection"), Block::Control(second.radio)),
            zone_block,
        ]);
        Self { hour, minute, second, timezone }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.timezone.edit_start(def, form);
        self.second.apply(form, def.int(0) == 1, def.int(3), def.int(4));
        self.minute.apply(form, def.int(1) == 1, def.int(5), def.int(6));
        self.hour.apply(form, def.int(2) == 1, def.int(7), def.int(8));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (s, m, h) = (self.second.filter(form), self.minute.filter(form), self.hour.filter(form));
        vec![i32::from(s.0), i32::from(m.0), i32::from(h.0), s.1, s.2, m.1, m.2, h.1, h.2]
    }

    fn string_param(&self, form: &Form) -> String {
        self.timezone.value(form)
    }

    fn time_based(&self) -> bool {
        true
    }
}

fn mask_filter(form: &mut Form, labels: Vec<Caption>, columns: usize) -> ControlId {
    let mut c = Checks::new(labels.into_iter().enumerate().map(|(i, l)| (i as i32, l)).collect());
    c.columns = columns;
    form.add(Control::Checks(c))
}

fn mask(form: &Form, id: ControlId) -> i32 {
    form.checks(id).map_or(0, |c| c.options.iter().filter(|(o, _)| checked(form, id, *o)).fold(0, |m, (o, _)| m | (1 << o)))
}

fn set_mask(form: &mut Form, id: ControlId, mask: i32) {
    let count = form.checks(id).map_or(0, |c| c.options.len());
    for o in 0..count as i32 {
        set_checked(form, id, o, mask & (1 << o) != 0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateMatches {
    weekday: ControlId,
    day: RangeFilter,
    month: ControlId,
    year: RangeFilter,
    timezone: Timezone,
}

impl Logic for DateMatches {
    fn build(form: &mut Form) -> Self {
        let weekday = mask_filter(form, (1..=7).map(|d| p(&format!("time.weekday.{d}"))).collect(), 2);
        let day = RangeFilter::build(form, 1, (1, 31), 25);
        let month = mask_filter(form, (1..=12).map(|m| p(&format!("time.month.{m}"))).collect(), 3);
        let year = RangeFilter::build(form, 0, (0, 9999), 35);
        let (timezone, zone_block) = Timezone::build(form);
        form.blocks.extend([
            section(p("time.weekday_selection"), Block::Control(weekday)),
            section(p("time.day_selection"), Block::Control(day.radio)),
            section(p("time.month_selection"), Block::Control(month)),
            section(p("time.year_selection"), Block::Control(year.radio)),
            zone_block,
        ]);
        Self { weekday, day, month, year, timezone }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.timezone.edit_start(def, form);
        set_mask(form, self.weekday, def.int(2));
        self.day.apply(form, def.int(0) == 1, def.int(3), def.int(4));
        set_mask(form, self.month, def.int(5));
        self.year.apply(form, def.int(1) == 1, def.int(6), def.int(7));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (d, y) = (self.day.filter(form), self.year.filter(form));
        vec![i32::from(d.0), i32::from(y.0), mask(form, self.weekday), d.1, d.2, mask(form, self.month), y.1, y.2]
    }

    fn string_param(&self, form: &Form) -> String {
        self.timezone.value(form)
    }

    fn time_based(&self) -> bool {
        true
    }
}
