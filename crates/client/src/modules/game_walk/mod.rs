mod ground;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

pub use self::ground::{way, way_of};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_avatar::own_unit;

pub const MESSAGE: &str = "MoveAvatar";

#[derive(Default)]
pub struct Walk;

impl ModuleDef<Client> for Walk {
    const MANIFEST: Manifest = Manifest::new("game_walk").describe("Walks to the clicked tile").deps(&["game_room"]).layer(1);
}

pub fn keep_ways_of(state: &mut State, body: Option<&[u8]>) {
    let goal = body.and_then(|body| {
        let mut reader = Reader::new(body);
        Some((reader.int().ok()?, reader.int().ok()?))
    });
    let me = own_unit(state);
    state.units.ways_ahead.retain(|way| Some(way.index) != me || (goal.is_some() && way.tiles.last().copied() == goal));
}

impl Module<Client> for Walk {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::TileClicked { x, y } = *event
            && ctx.state.placing.is_none()
            && !ctx.state.area_selection.move_blocked()
            && ctx.state.cinematic.allows_walking()
            && !ctx.state.spectator.is_watching()
        {
            ctx.send(MESSAGE, |w| {
                w.int(x).int(y);
            });
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, _: &mut Frame) {
        let now = ctx.time() * 1000.0;
        for way in std::mem::take(&mut ctx.state.units.ways_ahead) {
            let places = ground::places(ctx.state, &way.tiles);
            if let Some(unit) = ctx.state.units.map.get_mut(&way.index) {
                unit.plan_ahead(places, now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::modules::game_avatar::WayAhead;

    #[test]
    fn a_walk_that_is_not_sent_or_goes_somewhere_else_is_not_shown() {
        let goes = |x: i32| -> Vec<u8> { [x, 4].into_iter().flat_map(i32::to_be_bytes).collect() };
        let mut engine = Engine::new(Default::default(), |_| {});
        let state = &mut engine.state;
        state.units.ways_ahead = vec![WayAhead { index: 9, tiles: vec![(5, 4)] }];
        for body in [Some(goes(5)), Some(goes(6)), None] {
            keep_ways_of(state, body.as_deref());
            assert_eq!(state.units.ways_ahead.len(), 1, "the one of somebody else stays");
        }
    }
}
