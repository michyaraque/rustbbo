mod collect;
mod countries;
mod field;
mod minimized;
mod steps;
mod verify;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    PhoneCollection, PhoneCollectionState, PhoneResult, PhoneStatus, ResetPhoneNumberState, SetPhoneNumberVerificationStatus,
};
use proto::wire::{Reader, WireResult};

use self::collect::Collect;
use self::minimized::Minimized;
use self::steps::{CodeAnswer, NumberAnswer, Step};
use self::verify::Verify;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::session::phone;

const NAME: &str = "game_phone";
const STATE: &str = "PhoneCollectionState";
const NUMBER_RESULT: &str = "TryPhoneNumberResult";
const CODE_RESULT: &str = "TryVerificationCodeResult";
const MILLISECONDS: f64 = 1000.0;

#[derive(Default)]
pub struct PhoneVerification {
    collect: Option<Collect>,
    minimized: Option<Minimized>,
    verify: Option<Verify>,
}

impl ModuleDef<Client> for PhoneVerification {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Verification of the phone number: asking for the number and for the code sent to it")
        .deps(&["game_session"])
        .autoload(43)
        .packets(&["PhoneCollectionState", "TryPhoneNumberResult", "TryVerificationCodeResult"])
        .layer(113);
}

fn refusal(ctx: &mut Ctx, step: &str, status: PhoneStatus) {
    let key = |status: PhoneStatus| format!("phone.number.{step}.error.{}", status.to_wire());
    let known = ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.texts.get(&key(status)).is_some());
    let reason = key(if known { status } else { PhoneStatus::Error });
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: "${generic.alert.title}".into(), summary: format!("${{{reason}}}") }));
}

impl PhoneVerification {
    fn close_collect(&mut self, ctx: &mut Ctx) {
        if let Some(collect) = self.collect.take() {
            collect.close(ctx.state);
        }
    }

    fn close_verify(&mut self, ctx: &mut Ctx) {
        if let Some(verify) = self.verify.take() {
            verify.close(ctx.state);
        }
    }

    fn ask_number(&mut self, ctx: &mut Ctx) {
        self.close_collect(ctx);
        self.collect = Collect::open(ctx);
    }

    fn ask_code(&mut self, ctx: &mut Ctx, reset_wait_ms: i32) {
        self.close_verify(ctx);
        let retry_at = ctx.time() + f64::from(reset_wait_ms) / MILLISECONDS;
        self.verify = Verify::open(ctx, retry_at);
    }

    fn minimize(&mut self, ctx: &mut Ctx) {
        self.close_collect(ctx);
        self.minimized = Minimized::open(ctx);
    }

    fn restore(&mut self, ctx: &mut Ctx) {
        if let Some(minimized) = self.minimized.take() {
            minimized.close(ctx.state);
        }
        self.ask_number(ctx);
    }

    fn on_state(&mut self, ctx: &mut Ctx, state: PhoneCollectionState) {
        ctx.state.phone.report(state);
        match steps::of_state(state) {
            Some(Step::AskCode) => {
                self.close_collect(ctx);
                self.ask_code(ctx, state.reset_wait_ms);
            }
            Some(Step::AskNumber) => self.ask_number(ctx),
            Some(Step::Finished) => {
                self.close_collect(ctx);
                self.close_verify(ctx);
            }
            None => {}
        }
    }

    fn on_number(&mut self, ctx: &mut Ctx, result: PhoneResult) {
        match steps::of_number(result.status) {
            NumberAnswer::Verified => self.close_collect(ctx),
            NumberAnswer::CodeSent => {
                self.close_collect(ctx);
                self.ask_code(ctx, result.reset_wait_ms);
            }
            NumberAnswer::Refused => {
                if self.minimized.is_some() {
                    self.restore(ctx);
                } else if self.collect.is_none() {
                    self.ask_number(ctx);
                }
                refusal(ctx, "collect", result.status);
                if let Some(collect) = self.collect.as_mut() {
                    collect.refused(ctx.state);
                }
            }
        }
    }

    fn on_code(&mut self, ctx: &mut Ctx, result: PhoneResult) {
        match steps::of_code(result.status) {
            CodeAnswer::Verified => self.close_verify(ctx),
            CodeAnswer::Refused => {
                if self.verify.is_none() {
                    self.ask_code(ctx, result.reset_wait_ms);
                }
                refusal(ctx, "verify", result.status);
                if let Some(verify) = self.verify.as_mut() {
                    verify.refused(ctx.state);
                }
            }
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            STATE => self.on_state(ctx, PhoneCollectionState::parse(r)?),
            NUMBER_RESULT => self.on_number(ctx, PhoneResult::parse(r)?),
            CODE_RESULT => self.on_code(ctx, PhoneResult::parse(r)?),
            _ => {}
        }
        Ok(())
    }

    fn collect_click(&mut self, ctx: &mut Ctx, click: collect::Click) {
        match click {
            collect::Click::Minimize => self.minimize(ctx),
            collect::Click::NeverAgain => ctx.emit(Event::Alert(Alert {
                kind: AlertKind::ConfirmThen(ConfirmAction::NeverAskPhone),
                title: "${phone.number.never.again.confirm.title}".into(),
                summary: "${phone.number.never.again.confirm.text}".into(),
            })),
            collect::Click::Submit => {
                if let Some(request) = self.collect.as_mut().map(|collect| collect.submit(ctx.state)) {
                    ctx.post(&request);
                }
            }
        }
    }

    fn verify_click(&mut self, ctx: &mut Ctx, click: verify::Click) {
        match click {
            verify::Click::Reset => {
                self.close_verify(ctx);
                ctx.post(&ResetPhoneNumberState);
            }
            verify::Click::Submit => {
                if let Some(code) = self.verify.as_mut().and_then(|verify| verify.submit(ctx.state)) {
                    ctx.post(&code);
                }
            }
        }
    }
}

impl Module<Client> for PhoneVerification {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if !ctx.state.boot.as_ref().is_some_and(|boot| phone::enabled(&boot.gamedata.variables)) {
            return;
        }
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if matches!(event, Event::Confirmed(ConfirmAction::NeverAskPhone)) {
            ctx.post(&SetPhoneNumberVerificationStatus(PhoneCollection::NeverAgain));
            return self.close_collect(ctx);
        }
        if self.minimized.as_mut().is_some_and(|minimized| minimized.event(ctx.state, event)) {
            return self.restore(ctx);
        }
        if let Some(click) = self.collect.as_mut().and_then(|collect| collect.event(ctx.state, event)) {
            return self.collect_click(ctx, click);
        }
        if let Some(click) = self.verify.as_mut().and_then(|verify| verify.event(ctx.state, event)) {
            self.verify_click(ctx, click);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(minimized) = self.minimized.as_mut() {
            minimized.draw(ctx, frame);
        }
        if let Some(collect) = self.collect.as_mut() {
            collect.draw(ctx, frame);
        }
        if let Some(verify) = self.verify.as_mut() {
            verify.draw(ctx, frame);
        }
    }
}
