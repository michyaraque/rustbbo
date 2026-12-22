use proto::wire::Writer;

use super::VariableLeaderboards;
use crate::engine::Engine;
use crate::host::{Event, Settings};
use crate::modules::game_room::Room;

const ROOM: i32 = 5;
const REQUEST: &str = "VariableLeaderboardReplaceSubscription";

fn feed(engine: &mut Engine, name: &str, f: impl FnOnce(&mut Writer)) {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    engine.modules.packet(&mut engine.state, name, &out[6..]);
}

fn requests(engine: &mut Engine) -> usize {
    let mut count = 0;
    engine.modules.bus.outbox.drain(|name, _| count += usize::from(name == REQUEST));
    count
}

fn enter(engine: &mut Engine) -> usize {
    feed(engine, "RoomEntryInfo", |w| {
        w.int(ROOM).bool(false);
    });
    requests(engine)
}

#[test]
fn entering_the_same_room_again_asks_for_its_leaderboards_again() {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<VariableLeaderboards>();
    });
    for name in ["game_room", "game_wired_leaderboard"] {
        engine.modules.load(&mut engine.state, name).unwrap();
    }
    assert_eq!(enter(&mut engine), 1);
    assert_eq!(enter(&mut engine), 0);
    engine.modules.emit(&mut engine.state, Event::RoomSessionStarted { room_id: ROOM });
    assert_eq!(enter(&mut engine), 1);
}
