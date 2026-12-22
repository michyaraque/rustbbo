use super::super::super::sources;
use super::super::super::controls::{Converter, NumberInput};
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Radio, RadioItem, section};
use super::{Captured, Def, Logic, Request, checked, dropdown_value, furni_or_users, hand_items, input, number, number_value, p, radio, radio_value, select_hand_item, set_checked, set_number, set_radio, set_slider, set_text, slider, slider_value, text};

const EFFECT_ID_WIDTH: i32 = 200;
const DIRECTIONS: i32 = 8;
const DIRECTION_COLUMNS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WearingEffect {
    effect: ControlId,
}

impl Logic for WearingEffect {
    fn build(form: &mut Form) -> Self {
        let mut n = NumberInput::new(0, i32::MIN, i32::MAX, EFFECT_ID_WIDTH, 0, false);
        n.tooltip = Some("wiredfurni.tooltip.effectid".into());
        let effect = number(form, n);
        form.blocks.push(section(p("effectid"), Block::Control(effect)));
        Self { effect }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.effect, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.effect)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacingDirection {
    directions: ControlId,
}

impl Logic for FacingDirection {
    fn build(form: &mut Form) -> Self {
        let mut c = Checks::new((0..DIRECTIONS).map(|d| (d, Caption::Raw(String::new()))).collect());
        c.columns = DIRECTION_COLUMNS;
        c.icons = (0..DIRECTIONS).map(|d| Some(format!("move_{d}"))).collect();
        let directions = form.add(Control::Checks(c));
        form.blocks.push(section(p("direction_selection"), Block::Control(directions)));
        Self { directions }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mask = def.int(0);
        for d in 0..DIRECTIONS {
            set_checked(form, self.directions, d, mask & (1 << d) > 0);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mask = (0..DIRECTIONS).filter(|d| checked(form, self.directions, *d)).fold(0, |m, d| m | (1 << d));
        vec![mask]
    }
}

fn comparison(form: &mut Form) -> ControlId {
    radio(form, &[(0, p("comparison.0")), (1, p("comparison.1")), (2, p("comparison.2"))], 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockTimeMatches {
    seconds: ControlId,
    minutes: ControlId,
    comparison: ControlId,
}

impl Logic for ClockTimeMatches {
    fn build(form: &mut Form) -> Self {
        let (seconds, seconds_block) =
            slider(form, "wiredfurni.params.clock_seconds_elapsed", "seconds", Converter::Pulses, (0, 119, 1), false);
        let (minutes, minutes_block) =
            slider(form, "wiredfurni.params.clock_minutes_elapsed", "minutes", Converter::Integer, (0, 99, 1), false);
        let comparison = comparison(form);
        form.blocks.extend([section(p("comparison_selection"), Block::Control(comparison)), minutes_block, seconds_block]);
        Self { seconds, minutes, comparison }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.seconds, def.int(0) * 2 + def.int(2));
        set_slider(form, self.minutes, def.int(1));
        set_radio(form, self.comparison, def.int(3));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let seconds = slider_value(form, self.seconds);
        vec![seconds.div_euclid(2), slider_value(form, self.minutes), seconds.rem_euclid(2), radio_value(form, self.comparison)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelMatches {
    level: ControlId,
    comparison: ControlId,
}

impl Logic for LevelMatches {
    fn build(form: &mut Form) -> Self {
        let (level, level_block) = slider(form, "wiredfurni.params.level_selection", "level", Converter::Integer, (1, 30, 1), true);
        set_slider(form, level, 1);
        let comparison = comparison(form);
        form.blocks.extend([level_block, section(p("comparison_selection"), Block::Control(comparison))]);
        Self { level, comparison }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.level, def.int(0));
        set_radio(form, self.comparison, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![slider_value(form, self.level), radio_value(form, self.comparison)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSourceQuantity {
    users: bool,
    amount: ControlId,
    comparison: ControlId,
}

impl Logic for InputSourceQuantity {
    fn build(form: &mut Form) -> Self {
        let comparison = comparison(form);
        let (amount, amount_block) = slider(form, "wiredfurni.params.setamount2", "", Converter::Integer, (0, 100, 1), true);
        form.blocks.extend([section(p("comparison_selection"), Block::Control(comparison)), amount_block]);
        Self { users: false, amount, comparison }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.users = def.flag(0);
        set_slider(form, self.amount, def.int(1));
        set_radio(form, self.comparison, def.int(2));
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.users)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.users = target == sources::USERS;
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(self.users), slider_value(form, self.amount), radio_value(form, self.comparison)]
    }
}

const AVATAR_NAME_LENGTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggererMatches {
    user_type: ControlId,
    pick: ControlId,
    name: ControlId,
}

impl Logic for TriggererMatches {
    fn build(form: &mut Form) -> Self {
        let user_type = radio(form, &[(1, p("usertype.1")), (2, p("usertype.2")), (4, p("usertype.4"))], 1);
        let name = input(form, AVATAR_NAME_LENGTH, Some("wiredfurni.tooltip.avatarname"));
        let mut certain = RadioItem::text(1, p("certainavatar"));
        certain.under = Some(Block::Control(name));
        let pick = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("anyavatar")), certain], 1)));
        form.blocks.extend([section(p("usertype"), Block::Control(user_type)), section(p("picktriggerer"), Block::Control(pick))]);
        Self { user_type, pick, name }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.user_type, def.int(0));
        let named = !def.string().is_empty();
        set_radio(form, self.pick, i32::from(named));
        set_text(form, self.name, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.user_type)]
    }

    fn string_param(&self, form: &Form) -> String {
        if radio_value(form, self.pick) == 1 { text(form, self.name) } else { String::new() }
    }
}

const ACTOR_HAND_ITEMS: [i32; 8] = [0, 2, 5, 7, 8, 9, 10, 27];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasHandItem {
    item: ControlId,
    capture: ControlId,
}

impl Logic for HasHandItem {
    fn build(form: &mut Form) -> Self {
        let item = hand_items(form, &ACTOR_HAND_ITEMS);
        let capture = form.add(Control::Button(p("capture.handitem")));
        form.blocks.push(section(p("handitem"), Block::List(List::vertical(vec![Block::Control(item), Block::Control(capture)]))));
        Self { item, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        select_hand_item(form, self.item, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let item = dropdown_value(form, self.item);
        vec![if item == -1 { 0 } else { item }]
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureHandItem } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: Captured) {
        let Captured::HandItem(item) = value else { return };
        select_hand_item(form, self.item, item);
    }
}

const DATE_INPUT_LENGTH: usize = 1000;
const DATE_FORMAT_TOOLTIP: &str = "YYYY/MM/DD HH:MM";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateRangeActive {
    start: ControlId,
    end: ControlId,
}

impl Logic for DateRangeActive {
    fn build(form: &mut Form) -> Self {
        let start = input(form, DATE_INPUT_LENGTH, Some(DATE_FORMAT_TOOLTIP));
        let end = input(form, DATE_INPUT_LENGTH, Some(DATE_FORMAT_TOOLTIP));
        form.blocks.extend([section(p("startdate"), Block::Control(start)), section(p("enddate"), Block::Control(end))]);
        Self { start, end }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let zone = jiff::tz::TimeZone::system();
        let at = |i: usize| def.def.int_params.get(i).map(|&s| format_date(s, &zone)).unwrap_or_default();
        set_text(form, self.start, &at(0));
        set_text(form, self.end, &at(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let zone = jiff::tz::TimeZone::system();
        let mut params = Vec::new();
        if let Some(start) = parse_date(&text(form, self.start), &zone) {
            params.push(start);
            if let Some(end) = parse_date(&text(form, self.end), &zone) {
                params.push(end);
            }
        }
        params
    }
}

fn format_date(seconds: i32, zone: &jiff::tz::TimeZone) -> String {
    let Ok(t) = jiff::Timestamp::from_second(i64::from(seconds)) else { return String::new() };
    let d = t.to_zoned_datetime(zone.clone()).datetime();
    format!("{:04}/{:02}/{:02} {:02}:{:02}", d.year(), d.month(), d.day(), d.hour(), d.minute())
}

fn parse_date(text: &str, zone: &jiff::tz::TimeZone) -> Option<i32> {
    let (date, time) = text.trim().split_once(' ')?;
    let mut d = date.split('/').map(|p| p.parse::<i16>().ok());
    let (year, month, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.trim().split(':').map(|p| p.parse::<i8>().ok());
    let (hour, minute, second) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    if d.next().is_some() || t.next().is_some() {
        return None;
    }
    let civil = jiff::civil::DateTime::new(year, month as i8, day as i8, hour, minute, second, 0).ok()?;
    let zoned = civil.to_zoned_datetime(zone.clone()).ok()?;
    i32::try_from(zoned.timestamp().as_second()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_through_the_reference_format() {
        let zone = jiff::tz::TimeZone::UTC;
        assert_eq!(format_date(0, &zone), "1970/01/01 00:00");
        assert_eq!(parse_date("2026/12/19 13:05", &zone), Some(1_797_685_500));
        assert_eq!(format_date(1_797_685_500, &zone), "2026/12/19 13:05");
        assert_eq!(parse_date("tomorrow", &zone), None);
        assert_eq!(parse_date("2026/13/01 10:00", &zone), None);
    }
}
