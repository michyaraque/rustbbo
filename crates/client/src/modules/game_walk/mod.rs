use framework::{Manifest, Module, ModuleDef};

use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct Walk;

impl ModuleDef<Client> for Walk {
    const MANIFEST: Manifest = Manifest::new("game_walk").describe("Walks to the clicked tile").deps(&["game_room"]);
}

impl Module<Client> for Walk {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::TileClicked { x, y } = *event
            && ctx.state.placing.is_none()
            && !ctx.state.area_selection.move_blocked()
            && ctx.state.cinematic.allows_walking()
            && !ctx.state.spectator.is_watching()
        {
            ctx.send("MoveAvatar", |w| {
                w.int(x).int(y);
            });
        }
    }
}
