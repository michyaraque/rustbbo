use proto::wire::Writer;

use crate::engine::Engine;
use crate::host::Settings;
use crate::modules::game_room::Room;

use super::FurniLayer;

#[test]
fn furniture_aliases_reach_the_content_store() {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<FurniLayer>();
    });
    engine.modules.load(&mut engine.state, "game_furni").unwrap();
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    w.int(1).str("chair_a").str("chair_b");
    w.finish();
    engine.modules.packet(&mut engine.state, "FurnitureAliases", &out[6..]);
    assert_eq!(engine.state.assets.aliases.alias("chair_a"), "chair_b");
    assert_eq!(engine.state.assets.aliases.original("chair_b"), "chair_a");
}
