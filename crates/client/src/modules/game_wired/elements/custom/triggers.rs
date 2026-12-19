use super::super::super::controls::Converter;
use super::super::super::form::{Block, Caption, Control, ControlId, Form};
use super::{Def, Logic, Request, set_slider, slider, slider_value, usage_info};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockReachTime {
    seconds: ControlId,
    minutes: ControlId,
}

impl Logic for ClockReachTime {
    fn build(form: &mut Form) -> Self {
        let (seconds, seconds_block) =
            slider(form, "wiredfurni.params.clock_seconds_elapsed", "seconds", Converter::Pulses, (0, 119, 1), false);
        let (minutes, minutes_block) =
            slider(form, "wiredfurni.params.clock_minutes_elapsed", "minutes", Converter::Integer, (0, 99, 1), false);
        form.blocks.extend([minutes_block, seconds_block]);
        Self { seconds, minutes }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.seconds, def.int(0) * 2 + def.int(2));
        set_slider(form, self.minutes, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let seconds = slider_value(form, self.seconds);
        vec![seconds.div_euclid(2), slider_value(form, self.minutes), seconds.rem_euclid(2)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionCompleted;

impl Logic for TransactionCompleted {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.transaction_complete.usage_info"));
        Self
    }

    fn edit_start(&mut self, _def: &Def, _form: &mut Form) {}

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }
}

const TRANSACTION_FAILED_LINK: &str = "wiredmenu/open/variable_overview/@event.transaction_failed.reason";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionFailed {
    view: ControlId,
}

impl Logic for TransactionFailed {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.transaction_failed.usage_info"));
        let view = form.add(Control::Link(Caption::key("wiredfurni.view_in_menu")));
        form.blocks.push(Block::Control(view));
        Self { view }
    }

    fn edit_start(&mut self, _def: &Def, _form: &mut Form) {}

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.view { Request::Link(TRANSACTION_FAILED_LINK) } else { Request::None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInitialized;

impl Logic for RoomInitialized {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.room_initialized.usage_info"));
        Self
    }

    fn edit_start(&mut self, _def: &Def, _form: &mut Form) {}

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }
}
