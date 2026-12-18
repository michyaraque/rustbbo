use proto::messages::ItemDataUpdate;
use proto::wire::Writer;

use crate::engine::Engine;
use crate::host::Settings;
use crate::modules::game_room::Room;
use crate::modules::game_furni::wall_items::WallItems;

use super::Stickies;

fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    out[6..].to_vec()
}

fn feed(engine: &mut Engine, name: &str, f: impl FnOnce(&mut Writer)) {
    let b = body(f);
    engine.modules.packet(&mut engine.state, name, &b);
}

#[test]
fn item_data_is_kept_apart_from_the_note_colour() {
    let mut engine = Engine::new(Settings::default(), |m| {
        m.register::<Room>().register::<WallItems>().register::<Stickies>();
    });
    engine.modules.load(&mut engine.state, "game_room").unwrap();
    feed(&mut engine, "RoomReady", |w| {
        w.str("model_test").int(3);
    });
    feed(&mut engine, "Items", |w| {
        w.int(1).int(7).str("Tester");
        w.int(1);
        w.str("901").int(17).str(":w=2,0 l=8,40 r").str("9CFF9C").int(-1).int(2).int(7);
    });
    let update = ItemDataUpdate { id: 901, item_data: "9CFF9C water the plants".into() };
    feed(&mut engine, "ItemDataUpdate", |w| update.write(w));
    let note = &engine.state.furni.wall[&901];
    assert_eq!((note.data.as_str(), note.item_data.as_str()), ("9CFF9C", "9CFF9C water the plants"));
    assert!(engine.modules.is_loaded("game_furni_stickies"));
}

#[test]
fn editor_opens_beside_the_pointer_and_stays_on_screen() {
    use super::view::beside;
    assert_eq!(beside((300, 200), (180, 200), (1100, 720)), (316, 100));
    assert_eq!(beside((1000, 200), (180, 200), (1100, 720)), (804, 100));
    assert_eq!(beside((10, 20), (180, 200), (1100, 720)), (26, 0));
    assert_eq!(beside((500, 700), (180, 200), (1100, 720)), (516, 520));
}
