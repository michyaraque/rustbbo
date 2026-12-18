use proto::wire::{Reader, Writer};

use crate::engine::Engine;
use crate::host::{Event, Settings};
use crate::modules::game_room::Room;

use super::Effects;

fn feed(engine: &mut Engine, name: &str, f: impl FnOnce(&mut Writer)) {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    engine.modules.packet(&mut engine.state, name, &out[6..]);
}

fn sent(engine: &mut Engine) -> Vec<(&'static str, i32)> {
    let mut out = Vec::new();
    engine.modules.bus.outbox.drain(|name, frame| out.push((name, Reader::new(&frame[6..]).int().unwrap_or(i32::MIN))));
    out
}

fn engine() -> Engine {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<Effects>();
    });
    engine.modules.load(&mut engine.state, "game_avatar_effects").unwrap();
    feed(&mut engine, "AvatarEffects", |w| {
        w.int(2);
        w.int(12).int(0).int(3600).int(1).int(-1).bool(false);
        w.int(4).int(0).int(600).int(0).int(300).bool(false);
    });
    engine
}

#[test]
fn choosing_an_inactive_effect_activates_and_selects_it() {
    let mut engine = engine();
    engine.modules.emit(&mut engine.state, Event::SelectAvatarEffect(12));
    assert_eq!(sent(&mut engine), vec![("AvatarEffectActivated", 12), ("AvatarEffectSelected", 12)]);
    assert!(engine.state.avatar_effects.has_effect_on());
    engine.modules.emit(&mut engine.state, Event::SelectAvatarEffect(4));
    assert_eq!(sent(&mut engine), vec![("AvatarEffectSelected", 4)]);
}

#[test]
fn removing_the_effect_and_leaving_the_room_clear_the_selection() {
    let mut engine = engine();
    engine.modules.emit(&mut engine.state, Event::SelectAvatarEffect(4));
    sent(&mut engine);
    engine.modules.emit(&mut engine.state, Event::SelectAvatarEffect(-1));
    assert_eq!(sent(&mut engine), vec![("AvatarEffectSelected", -1)]);
    assert_eq!(engine.state.avatar_effects.last_activated(), -1);
    engine.modules.emit(&mut engine.state, Event::RoomLeft);
    assert_eq!(sent(&mut engine), vec![("AvatarEffectSelected", -1)]);
}

#[test]
fn activation_and_expiry_update_the_inventory() {
    let mut engine = engine();
    feed(&mut engine, "AvatarEffectActivated", |w| {
        w.int(12).int(3600).bool(false);
    });
    assert!(engine.state.avatar_effects.effects()[0].in_use);
    feed(&mut engine, "AvatarEffectExpired", |w| {
        w.int(12);
    });
    assert_eq!(engine.state.avatar_effects.effects().len(), 1);
    feed(&mut engine, "AvatarEffectAdded", |w| {
        w.int(7).int(0).int(60).bool(false);
    });
    assert_eq!(engine.state.avatar_effects.effects()[1].kind, 7);
}
