use proto::messages::VerifyCode;

use super::field::Field;
use crate::host::{Ctx, Event, Frame, State};
use crate::windows::view_panel::{Layer, Panel, has};

const VIEW: &str = "phonenumber_verify";
const INPUT: &str = "verification_code_input";
const MAX_CHARS: usize = 10;
const OK: &str = "ok_button";
const CLOSE: &str = "header_button_close";
const RESET: &str = "did_not_receive_code_link";
const WAIT: &str = "retry_wait_label";
const WAIT_TEXT: &str = "phone.number.verify.wait.remaining";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Submit,
    Reset,
}

pub struct Verify {
    panel: Panel,
    field: Field,
    retry_at: f64,
    shown: Option<i32>,
    sending: bool,
}

fn seconds_left(retry_at: f64, now: f64) -> i32 {
    (retry_at - now).max(0.0) as i32
}

impl Verify {
    pub fn open(ctx: &mut Ctx, retry_at: f64) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        let field = Field::new(&mut panel.window, INPUT, MAX_CHARS);
        panel.show(CLOSE, false);
        panel.window.enable(OK, false);
        let mut verify = Self { panel, field, retry_at, shown: None, sending: false };
        verify.count(ctx.state, ctx.time());
        Some(verify)
    }

    fn count(&mut self, state: &State, now: f64) {
        let left = seconds_left(self.retry_at, now);
        if self.shown.replace(left) == Some(left) {
            return;
        }
        self.panel.show(RESET, left == 0);
        self.panel.show(WAIT, left > 0);
        if left > 0 {
            let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(WAIT_TEXT)).unwrap_or_default();
            self.panel.caption(WAIT, text.replace("{0}", &left.to_string()));
        }
    }

    fn allow_sending(&mut self) {
        let ready = !self.sending && !self.field.is_pristine() && !self.field.text().is_empty();
        self.panel.window.enable(OK, ready);
    }

    pub fn refused(&mut self, state: &mut State) {
        self.sending = false;
        self.field.refuse(state, &mut self.panel.window);
        self.panel.window.enable(INPUT, true);
    }

    pub fn close(self, state: &mut State) {
        self.field.release(state);
    }

    pub fn submit(&mut self, state: &mut State) -> Option<VerifyCode> {
        let code = self.field.text().to_uppercase();
        if code.is_empty() || self.sending {
            return None;
        }
        self.sending = true;
        self.field.release(state);
        self.panel.window.enable(INPUT, false);
        Some(VerifyCode(code))
    }

    pub fn event(&mut self, state: &mut State, event: &Event) -> Option<Click> {
        let path = self.panel.clicked(&state.ui, event)?;
        if has(&path, RESET) {
            return Some(Click::Reset);
        }
        if has(&path, OK) {
            return Some(Click::Submit);
        }
        if has(&path, INPUT) {
            self.field.click(state, &mut self.panel.window);
        }
        None
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        self.count(ctx.state, now);
        self.field.sync(ctx.state, &mut self.panel.window);
        self.allow_sending();
        self.panel.draw(ctx, frame, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_counts_whole_seconds_down_to_zero() {
        assert_eq!([0.0, 0.5, 29.5, 31.0].map(|now| seconds_left(30.0, now)), [30, 29, 0, 0]);
    }
}
