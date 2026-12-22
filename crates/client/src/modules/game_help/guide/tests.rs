use proto::messages::{GuideOnDutyStatus, GuideSessionAttached, GuideTicket};
use proto::wire::Writer;

use super::Guide;
use crate::engine::Engine;
use crate::host::{ConfirmAction, Event, Settings};
use crate::modules::game_help::Help;
use crate::session::notification::HelpRequest;

fn engine() -> Engine {
    let mut engine = Engine::new(Settings::default(), |modules| {
        modules.register::<Help>().register::<Guide>();
    });
    for name in ["game_help", "game_help_guide"] {
        engine.modules.load(&mut engine.state, name).unwrap();
    }
    engine
}

fn feed(engine: &mut Engine, name: &str, write: impl FnOnce(&mut Writer)) {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    write(&mut w);
    w.finish();
    engine.modules.packet(&mut engine.state, name, &out[6..]);
}

fn sent(engine: &mut Engine) -> Vec<(&'static str, Vec<u8>)> {
    let mut messages = Vec::new();
    engine.modules.bus.outbox.drain(|name, body| messages.push((name, body.to_vec())));
    messages
}

fn names(engine: &mut Engine) -> Vec<&'static str> {
    sent(engine).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn a_tour_is_requested_only_once() {
    let mut engine = engine();
    for _ in 0..2 {
        engine.emit(Event::Help(HelpRequest::Guide(GuideTicket::UserTour)));
    }
    assert_eq!(names(&mut engine), ["GuideSessionCreate"]);
    feed(&mut engine, "GuideSessionDetached", |_| {});
    engine.emit(Event::Help(HelpRequest::Guide(GuideTicket::UserTour)));
    assert_eq!(names(&mut engine), ["GuideSessionCreate"]);
}

#[test]
fn an_unexpected_session_takes_the_helper_off_duty() {
    let mut engine = engine();
    let duty = |engine: &mut Engine| {
        engine.emit(Event::Help(HelpRequest::GuideTool));
        sent(engine).pop().map(|(_, body)| body.ends_with(&[1, 0, 0, 0]))
    };
    feed(&mut engine, "GuideOnDutyStatus", |w| GuideOnDutyStatus { on_duty: true, guides: 1, helpers: 1, guardians: 1 }.write(w));
    assert_eq!(duty(&mut engine), Some(true));
    let attached = GuideSessionAttached { as_guide: false, ticket: GuideTicket::Instructions, description: "help".into(), wait_seconds: 5 };
    feed(&mut engine, "GuideSessionAttached", |w| attached.write(w));
    assert_eq!(duty(&mut engine), Some(false));
}

#[test]
fn accepting_the_invitation_asks_for_the_room() {
    let mut engine = engine();
    engine.emit(Event::Confirmed(ConfirmAction::JoinGuidedUser));
    assert_eq!(names(&mut engine), ["GuideSessionGetRequesterRoom"]);
}
