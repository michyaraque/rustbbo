use super::super::variables::{finalize_value, init_value, value_id, value_of, value_section};
use super::super::{
    Def, Logic, Request, checked, dropdown, dropdown_value, furni_or_users, number_value, p, set_checked, set_dropdown, set_number,
};
use super::{option, vertical};
use crate::modules::game_wired::controls::NumberInput;
use crate::modules::game_wired::form::{Block, Checks, Control, ControlId, Form, List, Text, collapsible, section};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::Init;
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const SPEECH_HEIGHT: i32 = 58;
const SPEECH_MAX_LINES: usize = 8;
const SPEECH_MAX_CHARS: usize = 400;
const SPEECH_DURATION_WIDTH: i32 = 65;
const OPERATION_WIDTH: i32 = 100;
const COMPLETIONS: [&str; 5] = ["next", "timeout", "replaced", "wired", "speaker_left"];
const SPEECH_TARGETS: [i32; 2] = [crate::modules::game_wired::sources::GLOBAL, crate::modules::game_wired::sources::CONTEXT];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicSpeech {
    target_users: bool,
    message: super::super::messages::MessageField,
    show_next: ControlId,
    next_delay: ControlId,
    timeout: ControlId,
    timeout_delay: ControlId,
    reveal: ControlId,
    side: ControlId,
    variable: ControlId,
    operation: ControlId,
    value: ControlId,
    when: ControlId,
}

impl CinematicSpeech {
    fn operand(&self, form: &Form) -> bool {
        !super::super::variables::NO_OPERAND.contains(&dropdown_value(form, self.operation))
    }

    fn refresh(&self, form: &mut Form) {
        let operand = self.operand(form);
        form.set_section_disabled(self.value, !operand);
    }
}

impl Logic for CinematicSpeech {
    fn build(form: &mut Form) -> Self {
        let usage = super::super::messages::usage_info(form, "wiredfurni.params.cinematic.speech.usage");
        let (message, row) = super::super::messages::MessageField::build(form, SPEECH_HEIGHT, SPEECH_MAX_LINES, SPEECH_MAX_CHARS, None);
        let timeout_delay = form.add(Control::Number(NumberInput::new(4000, 1000, 60_000, SPEECH_DURATION_WIDTH, 0, false)));
        let next_delay = form.add(Control::Number(NumberInput::new(1000, 0, 60_000, SPEECH_DURATION_WIDTH, 0, false)));
        let show_next =
            form.add(Control::Checks(Checks::new(vec![(0, p("cinematic.speech.show_next"))]).with_beside(0, Block::Control(next_delay))));
        let timeout =
            form.add(Control::Checks(Checks::new(vec![(0, p("cinematic.speech.timeout"))]).with_beside(0, Block::Control(timeout_delay))));
        let reveal = option(form, "cinematic.speech.reveal");
        let side = dropdown(form, vec![(0, p("cinematic.speech.speaker_side.0")), (1, p("cinematic.speech.speaker_side.1"))]);
        let variable = form.add(Control::Variable(Box::new(
            crate::modules::game_wired::varpick::VariablePicker::new(&ui::layout::Node::default(), 0).with_illumina_style(),
        )));
        let mut operations =
            crate::modules::game_wired::form::Dropdown::new(crate::modules::game_wired::form::DropdownWidth::Fixed(OPERATION_WIDTH));
        operations.show_more = Some(p("variables.operation.advanced"));
        operations.reinit(super::super::variables::operations(), -1);
        let operation = form.add(Control::Dropdown(operations));
        let (value, value_block) = value_section(form, Some("variables.reference_value"), (i32::MIN, i32::MAX), false, (1, 2));
        let when = form.add(Control::Checks(Checks::new(
            COMPLETIONS.iter().enumerate().map(|(i, k)| (i as i32, p(&format!("cinematic.speech.completion.{k}")))).collect(),
        )));
        let soft = form.metrics().soft_text_color;
        let completion = vertical(vec![
            Block::Text(Text::multiline(p("cinematic.speech.completion.info")).colored(soft)),
            Block::Control(variable),
            Block::List(List::row(vec![Block::Control(operation), value_block])),
            Block::Text(Text { bold: true, ..Text::multiline(p("cinematic.speech.completion.when")) }),
            Block::Control(when),
        ]);
        let open = form.add(Control::Expand(false));
        let side_label = Block::Text(Text::multiline(p("cinematic.speech.speaker_side")));
        form.blocks.extend([
            usage,
            section(p("message"), row),
            section(p("cinematic.speech.lifetime"), vertical(vec![Block::Control(show_next), Block::Control(timeout)])),
            section(p("cinematic.speech.visual_settings"), vertical(vec![Block::Control(reveal), side_label, Block::Control(side)])),
            collapsible(p("cinematic.speech.completion"), completion, open),
        ]);
        Self { target_users: false, message, show_next, next_delay, timeout, timeout_delay, reveal, side, variable, operation, value, when }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(0);
        self.message.start(def, form, def.string());
        set_checked(form, self.timeout, 0, def.int(1) != 0);
        set_number(form, self.timeout_delay, def.int(2));
        set_checked(form, self.reveal, 0, def.int(3) != 0);
        set_checked(form, self.show_next, 0, def.int(4) != 0);
        set_number(form, self.next_delay, def.int(5));
        if let Some(p) = form.variable_mut(self.variable) {
            p.init(
                def.variables(),
                crate::modules::game_wired::varpick::PickFilter::CanWrite,
                def.variable(0),
                crate::modules::game_wired::sources::USERS,
            );
        }
        let init = Init {
            variable_id: def.variable(1),
            target: def.int(9),
            option: def.int(7),
            literal: def.int(8),
            primary: None,
            same_holder: false,
        };
        init_value(def, form, self.value, &SPEECH_TARGETS, init);
        if let Some(d) = form.dropdown_mut(self.operation) {
            d.reinit(super::super::variables::operations(), def.int(6));
        }
        let mask = def.int(11);
        for i in 0..COMPLETIONS.len() as i32 {
            set_checked(form, self.when, i, mask & (1 << i) != 0);
        }
        set_dropdown(form, self.side, def.int(10));
        self.refresh(form);
    }

    fn string_param(&self, form: &Form) -> String {
        self.message.text(form)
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
        let (option, number, target, _) = value_of(form, self.value);
        let mask = (0..COMPLETIONS.len() as i32).filter(|&i| checked(form, self.when, i)).fold(0, |m, i| m | (1 << i));
        vec![
            i32::from(self.target_users),
            i32::from(checked(form, self.timeout, 0)),
            number_value(form, self.timeout_delay),
            i32::from(checked(form, self.reveal, 0)),
            i32::from(checked(form, self.show_next, 0)),
            number_value(form, self.next_delay),
            dropdown_value(form, self.operation),
            if self.operand(form) { option } else { 0 },
            number,
            target,
            dropdown_value(form, self.side),
            mask,
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let picked = form.variable(self.variable).map_or_else(|| NO_VARIABLE_ID.to_string(), |p| p.selected_id());
        vec![picked, value_id(form, self.value)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.operation {
            self.refresh(form);
        }
        self.message.changed(form, control)
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }

    fn message_preview(&self, form: &Form) -> Option<(ControlId, crate::modules::game_wired::message_editor::Preview)> {
        use super::super::messages::{NOTIFICATION_INFO, WIDE_BUBBLE};
        self.message.preview(form, NOTIFICATION_INFO, crate::modules::game_chat::bubble::ChatKind::Speak, WIDE_BUBBLE, Some(String::new()))
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.variable) {
            p.finalize(history);
        }
        finalize_value(form, self.value, history);
    }
}
