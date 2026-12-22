use super::super::{
    Def, Logic, Request, checked, checks, dropdown, dropdown_value, input, p, radio, radio_value, set_checked, set_dropdown, set_radio,
    set_slider, set_text, slider, slider_value, text, usage_info,
};
use crate::modules::game_wired::controls::Converter;
use crate::modules::game_wired::form::{Block, Caption, ControlId, Form, List, Text, section};
use crate::modules::game_wired::input_sources::SourceBase;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustClock {
    seconds: ControlId,
    minutes: ControlId,
    operator: ControlId,
}

impl Logic for AdjustClock {
    fn build(form: &mut Form) -> Self {
        let (seconds, seconds_block) = slider(form, "wiredfurni.params.clock_seconds", "seconds", Converter::Pulses, (0, 119, 1), false);
        let (minutes, minutes_block) = slider(form, "wiredfurni.params.clock_minutes", "minutes", Converter::Integer, (0, 99, 1), false);
        let operator = radio(form, &[(0, p("operator.0")), (1, p("operator.1")), (2, p("operator.2"))], 1);
        form.blocks.extend([section(p("choose_type"), Block::Control(operator)), minutes_block, seconds_block]);
        Self { seconds, minutes, operator }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.seconds, def.int(0) * 2 + def.int(2));
        set_slider(form, self.minutes, def.int(1));
        set_radio(form, self.operator, def.int(3));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let seconds = slider_value(form, self.seconds);
        vec![seconds.div_euclid(2), slider_value(form, self.minutes), seconds.rem_euclid(2), radio_value(form, self.operator)]
    }
}

const LOG_MESSAGE_LENGTH: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteToLogs {
    level: ControlId,
    message: ControlId,
}

impl Logic for WriteToLogs {
    fn build(form: &mut Form) -> Self {
        let level = dropdown(form, (0..4).map(|i| (i, p(&format!("write_to_logs.log_level.{i}")))).collect());
        let message = input(form, LOG_MESSAGE_LENGTH, None);
        form.blocks.extend([
            section(p("write_to_logs.log_level.title"), Block::Control(level)),
            section(p("write_to_logs.log_message.title"), Block::Control(message)),
        ]);
        Self { level, message }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.level, def.int(0));
        set_text(form, self.message, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.level)]
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendSignal {
    options: ControlId,
}

impl Logic for SendSignal {
    fn build(form: &mut Form) -> Self {
        let options = checks(form, vec![(0, p("signal.split_furni")), (1, p("signal.split_users"))]);
        form.blocks.push(section(p("signal.send_options"), Block::Control(options)));
        Self { options }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.options, 0, def.flag(0));
        set_checked(form, self.options, 1, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.options, 0)), i32::from(checked(form, self.options, 1))]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        let Some(option) = (control == self.options).then(|| form.checks(control).and_then(|c| c.last_toggled)).flatten() else {
            return Request::None;
        };
        if !checked(form, control, option) {
            return Request::None;
        }
        Request::Confirm {
            title: "${wiredfurni.params.signal_warning.title}",
            body: "${wiredfurni.params.signal_warning.desc}",
            undo: (control, option),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelTransaction {
    criteria: ControlId,
}

impl Logic for CancelTransaction {
    fn build(form: &mut Form) -> Self {
        let criteria = radio(form, &[(0, p("cancel_transaction.match_criteria.0")), (1, p("cancel_transaction.match_criteria.1"))], 1);
        form.blocks.extend([
            usage_info(form, "wiredfurni.params.cancel_transaction.usage_info"),
            section(p("cancel_transaction.match_criteria"), Block::Control(criteria)),
        ]);
        Self { criteria }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.criteria, def.int(0));
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Furni && id == 0 && radio_value(form, self.criteria) == 1
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.criteria)]
    }
}

const TRACK_ID_LENGTH: usize = 100;
const TRACK_ID_RESTRICT: &str = "^\t";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetRewardTrack {
    track: ControlId,
}

impl Logic for ResetRewardTrack {
    fn build(form: &mut Form) -> Self {
        let track = input(form, TRACK_ID_LENGTH, None);
        if let Some(t) = form.input_mut(track) {
            t.restrict = Some(TRACK_ID_RESTRICT);
        }
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(Caption::key("wiredfurni.params.reward_track.track_id")) };
        let row = List::line(vec![Block::Text(label), Block::Control(track)]);
        form.blocks.push(section(p("reward_track.reset.track"), Block::List(row)));
        Self { track }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_text(form, self.track, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.track)
    }
}
