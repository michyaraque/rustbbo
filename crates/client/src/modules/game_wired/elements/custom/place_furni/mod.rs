#[cfg(test)]
mod tests;

use super::super::super::controls::NumberInput;
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Radio, RadioItem, Text, collapsible, section};
use super::super::super::input_sources::SourceBase;
use super::super::super::sources;
use super::super::super::value::{Init, OPTION_VARIABLE};
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, checks, furni_or_users, number, number_value, p, radio_value, set_checked, set_number, set_radio};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const TILE_OFFSET: i32 = 64;
const ALTITUDE_OFFSET: i32 = 8000;
const INPUT_WIDTH: i32 = 45;
const CUSTOM_LOCATION: i32 = 1;
const CUSTOM_ALTITUDE: i32 = 2;
const SPAWN_WITH_VARIABLE: i32 = 0;
const VALUE_SOURCE: (usize, usize) = (2, 1);
const OFFSETS: [(&str, i32); 3] =
    [("place_furni.offsets.x", TILE_OFFSET), ("place_furni.offsets.y", TILE_OFFSET), ("place_furni.offsets.altitude", ALTITUDE_OFFSET)];
const FIRST_OFFSET_PARAM: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceFurni {
    user_source: bool,
    location: ControlId,
    altitude: ControlId,
    offsets: ControlId,
    inputs: [ControlId; OFFSETS.len()],
    spawn: ControlId,
    variable: ControlId,
    value: ControlId,
    takes_value: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Expanded,
    Collapsed,
}

fn folding(form: &mut Form, title: Caption, child: Block, shown: Shown) {
    let expand = form.add(Control::Expand(shown == Shown::Expanded));
    form.blocks.push(collapsible(title, child, expand));
}

impl PlaceFurni {
    fn refresh(&mut self, form: &mut Form) {
        let valued = form.variable_mut(self.variable).and_then(VariablePicker::selected).is_some_and(|v| v.has_value);
        self.takes_value = valued && checked(form, self.spawn, SPAWN_WITH_VARIABLE);
        form.set_section_disabled(self.value, !self.takes_value);
    }
}

impl Logic for PlaceFurni {
    fn build(form: &mut Form) -> Self {
        let soft = form.metrics().soft_text_color;
        let usage = Text::multiline(p("place_furni.usage_info")).colored(soft);
        folding(form, p("general_box_info"), Block::Text(usage), Shown::Expanded);

        let option = |group: &str, id: i32| RadioItem::text(id, p(&format!("place_furni.{group}.{id}")));
        let info = Text::multiline(p("place_furni.target_location.0.info")).colored(soft);
        let source = RadioItem { under: Some(Block::Text(info)), ..option("target_location", 0) };
        let location = form.add(Control::Radio(Radio::grid(vec![source, option("target_location", 1)], 1)));
        folding(form, p("place_furni.target_location"), Block::Control(location), Shown::Expanded);

        let altitude = form.add(Control::Radio(Radio::grid((0..3).map(|id| option("target_altitude", id)).collect(), 1)));
        folding(form, p("place_furni.target_altitude"), Block::Control(altitude), Shown::Expanded);

        let inputs = OFFSETS.map(|(_, limit)| number(form, NumberInput::new(0, -limit, limit, INPUT_WIDTH, 0, false)));
        let mut offsets = Checks::new((0..).zip(OFFSETS).map(|(id, (caption, _))| (id, p(caption))).collect());
        for (id, input) in (0..).zip(inputs) {
            offsets = offsets.with_beside(id, Block::Control(input));
        }
        let offsets = form.add(Control::Checks(offsets));
        folding(form, p("place_furni.offsets"), Block::Control(offsets), Shown::Collapsed);

        let variable = form.add(Control::Variable(Box::new(VariablePicker::new(&ui::layout::Node::default(), 0).with_illumina_style())));
        let (value, value_block) = value_section(form, Some("place_furni.spawn_with_value"), (i32::MIN, i32::MAX), false, VALUE_SOURCE);
        let spawned = List::vertical(vec![section(p("variables.variable_selection"), Block::Control(variable)), value_block]);
        let spawn = checks(form, vec![(SPAWN_WITH_VARIABLE, p("place_furni.spawn_with_variable"))]);
        if let Some(c) = form.checks_mut(spawn) {
            c.under = vec![Some(Block::List(spawned))];
        }
        folding(form, p("place_furni.spawn_with_variable"), Block::Control(spawn), Shown::Collapsed);

        let mut element = Self { user_source: false, location, altitude, offsets, inputs, spawn, variable, value, takes_value: false };
        element.refresh(form);
        element
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.user_source = def.flag(0);
        set_radio(form, self.location, def.int(1));
        set_radio(form, self.altitude, def.int(2));
        for (id, (param, input)) in (0..).zip((FIRST_OFFSET_PARAM..).zip(self.inputs)) {
            set_number(form, input, def.int(param));
            set_checked(form, self.offsets, id, def.int(param) != 0);
        }
        if let Some(picker) = form.variable_mut(self.variable) {
            picker.init(def.variables(), PickFilter::Spawnable, def.variable(0), sources::FURNI);
        }
        let init = Init {
            variable_id: def.variable(1),
            target: def.int(9),
            option: def.int(7),
            literal: def.int(8),
            primary: None,
            same_holder: false,
        };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
        set_checked(form, self.spawn, SPAWN_WITH_VARIABLE, def.flag(6));
        self.refresh(form);
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.user_source)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.user_source = target == sources::USERS;
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged
            && id == 0
            && radio_value(form, self.location) != CUSTOM_LOCATION
            && radio_value(form, self.altitude) != CUSTOM_ALTITUDE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = vec![i32::from(self.user_source), radio_value(form, self.location), radio_value(form, self.altitude)];
        params
            .extend((0..).zip(self.inputs).map(|(id, input)| if checked(form, self.offsets, id) { number_value(form, input) } else { 0 }));
        let (option, literal, target, _) = value_of(form, self.value);
        let (option, literal) = if self.takes_value { (option, literal) } else { (0, 0) };
        params.extend([i32::from(checked(form, self.spawn, SPAWN_WITH_VARIABLE)), option, literal, target]);
        params
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let none = || NO_VARIABLE_ID.to_string();
        let spawned = form.variable(self.variable).filter(|_| checked(form, self.spawn, SPAWN_WITH_VARIABLE));
        let by_variable = self.takes_value && value_of(form, self.value).0 == OPTION_VARIABLE;
        vec![spawned.map_or_else(none, VariablePicker::selected_id), if by_variable { value_id(form, self.value) } else { none() }]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.spawn || control == self.variable {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if checked(form, self.spawn, SPAWN_WITH_VARIABLE)
            && let Some(picker) = form.variable_mut(self.variable)
        {
            picker.finalize(history);
        }
        if self.takes_value && value_of(form, self.value).0 == OPTION_VARIABLE {
            finalize_value(form, self.value, history);
        }
    }
}
