use super::super::super::controls::NumberInput;
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, section};
use super::{Def, Logic, checked, number, number_value, p, set_checked, set_number};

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
