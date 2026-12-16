use rustbbo_core::{Manifest, Module, ModuleDef};
use rustbbo_proto::messages::NavigatorSettings;
use rustbbo_proto::wire::Reader;

use crate::host::{Client, Ctx};

#[derive(Default)]
pub struct Navigator {
    entered: bool,
}

impl ModuleDef<Client> for Navigator {
    const MANIFEST: Manifest = Manifest::new("game_navigator").describe("Enters the start room and follows forwards").packets(&[
        "NavigatorSettings",
        "RoomEntryInfo",
        "RoomForward",
    ]);
}

pub fn open_room(ctx: &mut Ctx, room_id: i32) {
    log::info!("opening room {room_id}");
    ctx.send("OpenFlatConnection", |w| {
        w.int(room_id).str("").int(-1);
    });
}

impl Module<Client> for Navigator {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "NavigatorSettings" if !self.entered => {
                let Ok(s) = NavigatorSettings::parse(r) else {
                    return;
                };
                let target = if s.room_to_enter > 0 { s.room_to_enter } else { s.home_room };
                if target > 0 {
                    self.entered = true;
                    open_room(ctx, target);
                }
            }
            "RoomEntryInfo" => {
                if let Ok(id) = r.int() {
                    ctx.send("GetGuestRoom", |w| {
                        w.int(id).int(1).int(0);
                    });
                }
            }
            "RoomForward" => {
                if let Ok(id) = r.int() {
                    open_room(ctx, id);
                }
            }
            _ => {}
        }
    }
}
