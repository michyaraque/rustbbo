use super::super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::super::{
    Def, Logic, Request, checked, dropdown, dropdown_value, furni_or_users, number_value, p, set_checked, set_dropdown, set_number,
};
use super::{option, vertical};
use crate::modules::game_wired::controls::NumberInput;
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, List, Radio, RadioItem, Text, keyed, section};
use crate::modules::game_wired::input_sources::SourceBase;
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::Init;
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const OPTION_LITERAL: i32 = 0;
const ACTION_REMOVE: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicDarkness {
    action: ControlId,
    amount: ControlId,
    radius: ControlId,
    shape: ControlId,
    edge: ControlId,
    transition: ControlId,
    target_users: bool,
}

fn darkness(form: &mut Form, name: &str, options: &[i32]) -> ControlId {
    dropdown(form, options.iter().map(|o| (*o, p(&format!("darkness.{name}.{o}")))).collect())
}

fn without_splitter(block: Block) -> Block {
    match block {
        Block::Section(mut s) => {
            s.splitter = false;
            Block::Section(s)
        }
        other => other,
    }
}

impl CinematicDarkness {
    fn refresh(&self, form: &mut Form) {
        let removing = dropdown_value(form, self.action) == ACTION_REMOVE;
        for id in [self.amount, self.shape, self.edge] {
            form.set_section_disabled(id, removing);
        }
    }

    fn init(def: &Def, form: &mut Form, id: ControlId, first: usize, variable: usize) {
        let option = def.int(first);
        let variable_id = if option == OPTION_LITERAL { NO_VARIABLE_ID } else { def.variable(variable) };
        let init = Init { variable_id, target: def.int(first + 2), option, literal: def.int(first + 1), primary: None, same_holder: false };
        init_value(def, form, id, &GLOBAL_AND_CONTEXT, init);
    }
}

impl Logic for CinematicDarkness {
    fn build(form: &mut Form) -> Self {
        let action = darkness(form, "action", &[0, 1]);
        let (amount, amount_block) = value_section(form, Some("darkness.amount"), (0, 100), false, (0, 1));
        let (radius, radius_block) = value_section(form, Some("darkness.radius"), (1, 25), false, (1, 2));
        let shape = darkness(form, "shape", &[0, 1, 2, 3]);
        let edge = darkness(form, "edge", &[0, 1, 2]);
        let transition = darkness(form, "transition", &[0, 1]);
        let light = vertical(vec![without_splitter(amount_block), without_splitter(radius_block)]);
        form.blocks.extend([
            section(p("darkness.action"), Block::Control(action)),
            keyed(section(p("darkness.light"), light), amount),
            section(p("darkness.shape"), Block::Control(shape)),
            section(p("darkness.edge"), Block::Control(edge)),
            section(p("darkness.transition"), Block::Control(transition)),
        ]);
        Self { action, amount, radius, shape, edge, transition, target_users: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(10);
        set_dropdown(form, self.action, def.int(0));
        Self::init(def, form, self.amount, 1, 0);
        Self::init(def, form, self.radius, 4, 1);
        set_dropdown(form, self.shape, def.int(7));
        set_dropdown(form, self.edge, def.int(8));
        set_dropdown(form, self.transition, def.int(9));
        self.refresh(form);
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.target_users)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 2 {
            self.target_users = target == sources::USERS;
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged && id == 2 && dropdown_value(form, self.action) == ACTION_REMOVE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (amount_option, amount, amount_target, _) = value_of(form, self.amount);
        let (radius_option, radius, radius_target, _) = value_of(form, self.radius);
        vec![
            dropdown_value(form, self.action),
            amount_option,
            amount,
            amount_target,
            radius_option,
            radius,
            radius_target,
            dropdown_value(form, self.shape),
            dropdown_value(form, self.edge),
            dropdown_value(form, self.transition),
            i32::from(self.target_users),
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.amount), value_id(form, self.radius)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.action {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.amount, history);
        finalize_value(form, self.radius, history);
    }
}

const FX_TYPES: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 8, 9];
const FX_POISON: i32 = 1;
const FX_DIZZY: i32 = 2;
const FX_FLASH: i32 = 3;
const FX_SHOCK: i32 = 5;
const FX_LOW_HEALTH: i32 = 6;
const FX_CLEAR: i32 = 8;
const FX_BLUR: i32 = 9;
const FX_TIMED: i32 = 0;
const FX_STAY: i32 = 1;
const FX_MIN_DURATION: i32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicFx {
    effect: ControlId,
    warning: ControlId,
    mode: ControlId,
    duration: ControlId,
    strength: ControlId,
    shake: ControlId,
}

impl CinematicFx {
    fn stays(&self, form: &Form) -> bool {
        [FX_POISON, FX_DIZZY, FX_LOW_HEALTH, FX_BLUR].contains(&dropdown_value(form, self.effect))
    }

    fn effect_changed(&self, form: &mut Form) {
        let effect = dropdown_value(form, self.effect);
        form.set_visible(self.warning, [FX_DIZZY, FX_FLASH, FX_BLUR].contains(&effect));
        form.set_visible(self.strength, effect != FX_CLEAR);
        form.set_visible(self.shake, effect == FX_SHOCK);
        let stays = self.stays(form);
        if let Some(r) = form.radio_mut(self.mode) {
            if r.selected == FX_STAY && !stays {
                r.select(FX_TIMED);
            }
            if let Some(item) = r.items.iter_mut().find(|i| i.id == FX_STAY) {
                item.disabled = !stays;
            }
        }
    }
}

impl Logic for CinematicFx {
    fn build(form: &mut Form) -> Self {
        let effect = dropdown(form, FX_TYPES.iter().map(|&t| (t, p(&format!("cinematic.fx.{t}")))).collect());
        let warning = form.add(Control::Anchor);
        let text = Text {
            key: Some(warning),
            ..Text::multiline(p("cinematic.fx.camera_control_warning")).colored(form.metrics().warning_text_color)
        };
        let duration = form.add(Control::Number(NumberInput::new(1000, FX_MIN_DURATION, 60_000, 45, 0, false)));
        let items = vec![
            RadioItem { beside: Some(Block::Control(duration)), ..RadioItem::text(FX_TIMED, p("cinematic.duration")) },
            RadioItem::text(FX_STAY, p("cinematic.fx.duration.stay_active")),
        ];
        let mode = form.add(Control::Radio(Radio::grid(items, 1)));
        let strength = form.add(Control::Number(NumberInput::new(50, 0, 100, 45, 0, false)));
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(p("cinematic.fx.strength")) };
        let strength_row = Block::List(List::line(vec![Block::Text(label), Block::Control(strength)]).keyed(strength));
        let shake = option(form, "cinematic.fx.shake");
        form.blocks.push(section(p("cinematic.fx.type"), vertical(vec![Block::Control(effect), Block::Text(text)])));
        form.blocks.push(section(p("cinematic.fx.settings"), vertical(vec![Block::Control(mode), strength_row, Block::Control(shake)])));
        Self { effect, warning, mode, duration, strength, shake }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.effect, def.int(0));
        let duration = def.int(1);
        set_number(form, self.duration, if duration > 0 { duration.max(FX_MIN_DURATION) } else { FX_MIN_DURATION });
        if let Some(r) = form.radio_mut(self.mode) {
            r.select(FX_TIMED);
        }
        set_number(form, self.strength, def.int(2));
        set_checked(form, self.shake, 0, def.flag(3));
        self.effect_changed(form);
        if duration == 0
            && self.stays(form)
            && let Some(r) = form.radio_mut(self.mode)
        {
            r.select(FX_STAY);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let timed = form.radio(self.mode).is_none_or(|r| r.selected == FX_TIMED);
        vec![
            dropdown_value(form, self.effect),
            if timed { number_value(form, self.duration) } else { 0 },
            number_value(form, self.strength),
            i32::from(checked(form, self.shake, 0)),
        ]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.effect {
            self.effect_changed(form);
        }
        Request::None
    }
}
