mod furniture;
mod people;
mod pointer;
mod snow;

use framework::{Manifest, Module, ModuleDef};
use room::heightmap::FloorMap;
use snowwar::{Grid, TilePosition};

use self::furniture::{Furniture, Look};
use self::people::People;
use self::pointer::Pointer;
use self::snow::Splashes;
use super::SnowWarEvent;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_room::RoomView;

const ROOM_ID: i32 = 1;
const UNLIMITED_WALLS: i32 = -1;
const REFERENCE_FRAME_MS: f64 = 1000.0 / 60.0;

#[derive(Default)]
pub struct Arena {
    furniture: Furniture,
    people: People,
    splashes: Splashes,
    pointer: Pointer,
    subturns: i32,
    is_built: bool,
}

impl ModuleDef<Client> for Arena {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_arena")
        .describe("Arena of the snowball fight game: its room, furniture, players, snowballs and input")
        .deps(&["game_snowwar", "game_room", "game_furni", "game_avatar"])
        .autoload(50)
        .layer(21);
}

fn floor_map(grid: &Grid) -> FloorMap {
    let row = |y: i32| (0..grid.width()).map(move |x| if grid.has_tile(TilePosition { x, y }) { '0' } else { 'x' }).collect();
    let rows: Vec<String> = (0..grid.height()).map(row).collect();
    FloorMap::parse(&rows.join("\r"), false, UNLIMITED_WALLS)
}

fn empty_room(state: &mut State) {
    state.units.map.clear();
    state.furni.floor.clear();
    state.furni.wall.clear();
    state.furni.moving = None;
    state.furni.placing = None;
    state.furni.revision += 1;
    state.selected = None;
    state.placing = None;
}

impl Arena {
    fn build(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        empty_room(state);
        let session = &state.snow_war;
        let (Some(arena), Some(playing)) = (&session.arena, &session.playing) else { return };
        state.room = Some(RoomView::arena(ROOM_ID, floor_map(playing.game.stage().grid())));
        *self = Self { is_built: true, ..Self::default() };
        let look = Look { mode: session.mode, now_ms: ctx.bus.time * 1000.0 };
        self.furniture.place(&mut state.furni, state.boot.as_ref(), &arena.level, look);
    }

    fn leave(&mut self, state: &mut State) {
        if std::mem::take(&mut self.is_built) {
            empty_room(state);
            state.room = None;
            *self = Self::default();
        }
    }

    fn follow_match(&mut self, state: &mut State, now_ms: f64) {
        let Some(playing) = state.snow_war.playing.as_deref() else { return };
        let subturns = playing.game.subturns_played();
        let is_updated = state.snow_war.is_starting() || (state.snow_war.is_running() && subturns != self.subturns);
        self.subturns = subturns;
        if !is_updated {
            return;
        }
        self.people.follow(&mut state.units, playing, self.pointer.human, now_ms);
        Furniture::follow(&mut state.furni, playing);
    }
}

impl Module<Client> for Arena {
    fn unload(&mut self, ctx: &mut Ctx) {
        self.leave(ctx.state);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::SnowWar(SnowWarEvent::StageLoad) => return self.build(ctx),
            Event::SnowWar(SnowWarEvent::ArenaLeft) | Event::Disconnected { .. } => return self.leave(ctx.state),
            Event::RoomEntered { .. } => *self = Self::default(),
            _ => {}
        }
        if !self.is_built {
            return;
        }
        match *event {
            Event::SnowWar(SnowWarEvent::SnowballRemoved { splash: Some(at), .. }) => self.splashes.add(at, ctx.bus.time * 1000.0),
            Event::Hover { x, y } => self.pointer.hover(ctx.state, x, y),
            Event::Click { x, y } => pointer::click(ctx, x, y),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        if !self.is_built {
            return;
        }
        let now_ms = ctx.time() * 1000.0;
        if self.furniture.settles(ctx.state) {
            ctx.state.snow_war.stage_is_ready(ctx.bus);
        }
        self.follow_match(ctx.state, now_ms);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.is_built {
            return;
        }
        let now_ms = ctx.time() * 1000.0;
        self.pointer.draw(ctx.state, frame);
        snow::draw_snowballs(ctx.state, frame);
        self.splashes.draw(ctx.state, now_ms, frame);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::games::{GameLevel, GameMode};
    use snowwar::{Game, GhostMode};

    use super::*;

    #[test]
    fn holes_of_the_level_are_holes_of_the_room() {
        let level = GameLevel { width: 3, height: 2, height_map: "x00\r00x".into(), fuse_objects: Vec::new() };
        let game = Game::new(&level, GameMode::Teams, 2, 1, GhostMode::Disabled);
        let map = floor_map(game.stage().grid());
        assert!(map.get(0, 0) < 0 && map.get(2, 1) < 0);
        assert_eq!((map.get(1, 0), map.get(0, 1)), (0, 0));
    }
}
