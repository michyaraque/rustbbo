use super::super::{Def, Logic, p};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, List, Text, collapsible, section};

const SUBVARIABLE_NAME_WIDTH: i32 = 85;
const TIME_SUBVARIABLES: [(i32, &str); 10] = [
    (1, "milliseconds_of_seconds"),
    (2, "seconds_of_minute"),
    (3, "minute_of_hour"),
    (4, "hour_of_day"),
    (5, "day_of_week"),
    (6, "day_of_month"),
    (7, "day_of_year"),
    (8, "week_of_year"),
    (9, "month_of_year"),
    (10, "year"),
];
const ADVANCED_TIME_SUBVARIABLES: [(i32, &str); 7] =
    [(20, "millisecond"), (21, "second"), (22, "minute"), (23, "hour"), (24, "day"), (25, "week"), (26, "month")];

pub fn subvariable_creator(form: &mut Form, prefix: &str, subvariables: &[(i32, &str)]) -> ControlId {
    let mut checks = crate::modules::game_wired::form::Checks::new(
        subvariables.iter().map(|&(id, _)| (id, Caption::key(format!("{prefix}{id}")))).collect(),
    );
    for &(id, name) in subvariables {
        let mut input = TextInput::new(0);
        input.width = Some(SUBVARIABLE_NAME_WIDTH);
        input.readonly = true;
        input.set(name);
        let field = form.add(Control::Input(input));
        checks = checks.with_beside(id, Block::List(List::row(vec![Block::Spacer, Block::Control(field)])));
    }
    form.add(Control::Checks(checks))
}

pub fn subvariable_mask(form: &Form, id: ControlId) -> i32 {
    form.checks(id).map_or(0, |c| c.options.iter().zip(&c.selected).filter(|(_, on)| **on).fold(0, |m, ((o, _), _)| m | (1 << o)))
}

pub fn set_subvariable_mask(form: &mut Form, id: ControlId, mask: i32) {
    if let Some(c) = form.checks_mut(id) {
        for i in 0..c.options.len() {
            c.selected[i] = mask & (1 << c.options[i].0) != 0;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableTimeUtil {
    mode: ControlId,
    basic: ControlId,
    advanced: ControlId,
}

impl Logic for VariableTimeUtil {
    fn build(form: &mut Form) -> Self {
        let mode = super::super::dropdown(form, (0..3).map(|i| (i, p(&format!("time_util.mode.{i}")))).collect());
        let prefix = "wiredfurni.params.time_util.subvariable.";
        let basic = subvariable_creator(form, prefix, &TIME_SUBVARIABLES);
        let advanced = subvariable_creator(form, prefix, &ADVANCED_TIME_SUBVARIABLES);
        let open = form.add(Control::Expand(false));
        let info = Block::Text(Text::multiline(p("time_util.advanced_info")));
        form.blocks.extend([
            section(p("choose_type"), Block::Control(mode)),
            section(Caption::key("wiredfurni.params.create_subvariables"), Block::Control(basic)),
            collapsible(p("create_subvariables.advanced"), Block::List(List::vertical(vec![info, Block::Control(advanced)])), open),
        ]);
        Self { mode, basic, advanced }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let (mask, mode) = (def.int(0), def.int(1));
        set_subvariable_mask(form, self.basic, mask & 0xFFFF);
        set_subvariable_mask(form, self.advanced, ((mask as u32) & 0xFFFF_0000) as i32);
        let ruleset = def.def.context.ruleset_variables.as_deref().unwrap_or(&[]);
        let any = |f: fn(&proto::messages::WiredVariable) -> bool| ruleset.is_empty() || ruleset.iter().any(f);
        let mut options = Vec::new();
        if mode == 0 || any(|v| v.has_value) {
            options.push(crate::modules::game_wired::form::DropdownOption::new(0, p("time_util.mode.0")));
        }
        if mode == 1 || any(|v| v.can_read_creation_time) {
            options.push(crate::modules::game_wired::form::DropdownOption::new(1, p("time_util.mode.1")));
        }
        if mode == 2 || any(|v| v.can_read_last_update_time) {
            options.push(crate::modules::game_wired::form::DropdownOption::new(2, p("time_util.mode.2")));
        }
        if let Some(d) = form.dropdown_mut(self.mode) {
            d.reinit(options, mode);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![subvariable_mask(form, self.basic) | subvariable_mask(form, self.advanced), super::super::dropdown_value(form, self.mode)]
    }
}
