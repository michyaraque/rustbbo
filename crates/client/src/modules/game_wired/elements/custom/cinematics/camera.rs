use super::super::{Def, Logic, dropdown, dropdown_value, furni_or_users, named_number, number_value, p, set_dropdown, set_number};
use super::{duration, vertical, zoom_input};
use crate::modules::game_wired::controls::NumberInput;
use crate::modules::game_wired::form::{Block, ControlId, Form, section};
use crate::modules::game_wired::sources;

const EASING_INSTANT: i32 = 0;
const EASING_LINEAR: i32 = 1;
const EASINGS: [i32; 4] = [EASING_LINEAR, 2, 3, 4];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicFollow {
    target_users: bool,
}

impl Logic for CinematicFollow {
    fn build(_form: &mut Form) -> Self {
        Self { target_users: false }
    }

    fn edit_start(&mut self, def: &Def, _form: &mut Form) {
        self.target_users = def.flag(0);
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        vec![i32::from(self.target_users)]
    }
}

pub type CinematicCloseSpeech = CinematicFollow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicMove {
    duration: ControlId,
    easing: ControlId,
    target_users: bool,
}

impl Logic for CinematicMove {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(800, 100, 20_000), "wiredfurni.params.cinematic.duration");
        let easing = dropdown(form, EASINGS.iter().map(|&e| (e, p(&format!("cinematic.easing.{e}")))).collect());
        form.blocks.push(section(p("cinematic.movement"), vertical(vec![Block::Control(easing), duration_row])));
        Self { duration, easing, target_users: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0).clamp(100, 20_000));
        let easing = def.int(1);
        set_dropdown(form, self.easing, if easing == EASING_INSTANT { EASING_LINEAR } else { easing });
        self.target_users = def.flag(2);
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), dropdown_value(form, self.easing), i32::from(self.target_users)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicShake {
    duration: ControlId,
    strength: ControlId,
}

impl Logic for CinematicShake {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(1000, 0, 60_000), "wiredfurni.params.cinematic.duration");
        let (strength, strength_row) =
            named_number(form, NumberInput::new(8, 1, 20, 45, 0, false), "wiredfurni.params.cinematic.shake_strength");
        form.blocks.push(section(p("cinematic.shake"), vertical(vec![duration_row, strength_row])));
        Self { duration, strength }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_number(form, self.strength, def.int(1).clamp(1, 20));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), number_value(form, self.strength)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicZoom {
    duration: ControlId,
    zoom: ControlId,
}

impl Logic for CinematicZoom {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.duration");
        let (zoom, zoom_row) = named_number(form, zoom_input(), "wiredfurni.params.cinematic.zoom");
        form.blocks.push(section(p("cinematic.camera"), vertical(vec![duration_row, zoom_row])));
        Self { duration, zoom }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_number(form, self.zoom, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), number_value(form, self.zoom)]
    }
}
