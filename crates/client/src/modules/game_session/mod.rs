use framework::{Manifest, Module, ModuleDef};
use proto::messages::UserObject;
use proto::wire::Reader;

use crate::host::{Client, Ctx, Me};

#[derive(Default)]
pub struct Session;

impl ModuleDef<Client> for Session {
    const MANIFEST: Manifest =
        Manifest::new("game_session").describe("The logged in user").autoload(15).packets(&["UserObject", "UserRights"]);
}

impl Module<Client> for Session {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserObject" => {
                if let Ok(u) = UserObject::parse(r) {
                    log::info!("logged in as {} ({})", u.name, u.id);
                    let club_level = ctx.state.me.as_ref().map_or(0, |m| m.club_level);
                    ctx.state.me = Some(Me { id: u.id, name: u.name, figure: u.figure, club_level, respect_left: u.respect_left });
                }
            }
            "UserRights" => {
                if let (Ok(club), Some(me)) = (r.int(), ctx.state.me.as_mut()) {
                    me.club_level = club;
                }
            }
            _ => {}
        }
    }
}
