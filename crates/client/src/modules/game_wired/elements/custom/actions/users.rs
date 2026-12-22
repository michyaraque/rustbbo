use super::super::{
    Def, Logic, checked, checks, dropdown, dropdown_value, number, number_value, p, radio, radio_value, set_checked, set_dropdown,
    set_number, set_radio, set_slider, slider, slider_value,
};
use super::DEFAULT_NUMBER_WIDTH;
use crate::modules::game_wired::controls::{Converter, NumberInput};
use crate::modules::game_wired::form::{Block, Caption, ControlId, Form, List, section};

const SCORE_UNLIMITED: i32 = 11;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveScore {
    points: ControlId,
    times: ControlId,
    operation: ControlId,
}

impl Logic for GiveScore {
    fn build(form: &mut Form) -> Self {
        let (points, points_block) = slider(form, "wiredfurni.params.setpoints2", "", Converter::Integer, (1, 1000, 1), true);
        let (times, times_block) = slider(
            form,
            "wiredfurni.params.settimesingame",
            "times",
            Converter::CountOrUnlimited(SCORE_UNLIMITED),
            (1, SCORE_UNLIMITED, 1),
            false,
        );
        let operation = radio(form, &[(0, p("points_operation.0")), (1, p("points_operation.1"))], 1);
        form.blocks.extend([points_block, times_block, section(p("points_operation"), Block::Control(operation))]);
        Self { points, times, operation }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let (mut points, times) = (def.int(0), def.int(1));
        let mut negative = 0;
        if points < 0 {
            points = -points;
            negative = 1;
        }
        form.set_visible(self.times, times != 0);
        set_radio(form, self.operation, negative);
        set_slider(form, self.points, points);
        set_slider(form, self.times, if times == 0 { SCORE_UNLIMITED } else { times });
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let points = slider_value(form, self.points);
        let points = if radio_value(form, self.operation) == 1 { -points } else { points };
        let times = slider_value(form, self.times);
        vec![points, if times == SCORE_UNLIMITED { 0 } else { times }]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveScoreToTeam {
    score: GiveScore,
    team: ControlId,
}

impl Logic for GiveScoreToTeam {
    fn build(form: &mut Form) -> Self {
        let score = GiveScore::build(form);
        let teams: Vec<(i32, Caption)> = (1..=4).map(|t| (t, p(&format!("team.{t}")))).collect();
        let team = radio(form, &teams, 2);
        form.blocks.push(section(p("team"), Block::Control(team)));
        Self { score, team }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.score.edit_start(def, form);
        set_radio(form, self.team, def.def.int_params.get(2).copied().unwrap_or(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = self.score.int_params(form);
        params.push(radio_value(form, self.team));
        params
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeUser {
    effect: ControlId,
    cancel: ControlId,
}

impl Logic for FreezeUser {
    fn build(form: &mut Form) -> Self {
        let effect = dropdown(form, (0..=4).map(|d| (d, p(&format!("freeze.effect.{d}")))).collect());
        let cancel = checks(form, vec![(0, p("freeze.cancel_on_teleport"))]);
        let list = List::vertical(vec![Block::Control(effect), Block::Control(cancel)]);
        form.blocks.push(section(p("freeze.effect_selection"), Block::List(list)));
        Self { effect, cancel }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.effect, def.int(0));
        set_checked(form, self.cancel, 0, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.effect), i32::from(checked(form, self.cancel, 0))]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveEffect {
    effect: ControlId,
    priority: ControlId,
    kind: ControlId,
}

impl Logic for GiveEffect {
    fn build(form: &mut Form) -> Self {
        let effect = number(form, NumberInput::new(13, 0, 10_000, DEFAULT_NUMBER_WIDTH, 0, false));
        let priority = number(form, NumberInput::new(2, 0, 2, DEFAULT_NUMBER_WIDTH, 0, false));
        let kind = radio(form, &[(0, p("give_effect.type.0")), (1, p("give_effect.type.1"))], 2);
        form.blocks.extend([
            section(p("give_effect.id"), Block::Control(effect)),
            section(p("give_effect.priority"), Block::Control(priority)),
            section(p("give_effect.type"), Block::Control(kind)),
        ]);
        Self { effect, priority, kind }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.effect, def.int(0));
        set_number(form, self.priority, def.int(1));
        set_radio(form, self.kind, i32::from(def.flag(2)));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.effect), number_value(form, self.priority), radio_value(form, self.kind)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetClickSettings {
    user: ControlId,
    furni: ControlId,
}

impl Logic for SetClickSettings {
    fn build(form: &mut Form) -> Self {
        let user = dropdown(form, (0..3).map(|i| (i, p(&format!("click_settings.user.{i}")))).collect());
        let furni = dropdown(form, (0..2).map(|i| (i, p(&format!("click_settings.furni.{i}")))).collect());
        form.blocks
            .extend([section(p("click_settings.user"), Block::Control(user)), section(p("click_settings.furni"), Block::Control(furni))]);
        Self { user, furni }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.user, def.int(0));
        set_dropdown(form, self.furni, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.user), dropdown_value(form, self.furni)]
    }
}
