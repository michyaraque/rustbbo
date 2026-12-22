use avatar::compose::GameAction;
use glam::{DVec2, DVec3};
use room::furni::{FurniState, Layer, Visualizer};
use snowwar::TilePosition;

use crate::engine::pick::Target;
use crate::host::{Ctx, Frame, State};

const TARGET_SIZE: (f32, f32) = (46.0, 60.0);
const TARGET_OFFSET: (f32, f32) = (-23.0, -48.0);
const CURSOR: &str = "TileCursor";
const CURSOR_KIND: &str = "tile_cursor";
const ENABLED: i32 = 0;
const TEAM_CURSORS: [i32; 4] = [3, 2, 4, 5];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cursor {
    location: DVec3,
    state: i32,
}

#[derive(Default)]
pub struct Pointer {
    pub human: Option<i32>,
    cursor: Option<Cursor>,
    visualizer: Visualizer,
    layers: Vec<Layer>,
}

fn is_inside_target(state: &State, position: DVec3, x: f32, y: f32) -> Option<f64> {
    let (left, top, depth) = state.room.as_ref()?.screen(position)?;
    let center = state.screen.center();
    let (x, y) = (x - (left as f32 + center[0] + TARGET_OFFSET.0), y - (top as f32 + center[1] + TARGET_OFFSET.1));
    ((0.0..TARGET_SIZE.0).contains(&x) && (0.0..TARGET_SIZE.1).contains(&y)).then_some(depth)
}

fn human_at(state: &State, x: f32, y: f32) -> Option<i32> {
    let (px, py) = state.screen.unzoom(x, y);
    let targeted = state.units.map.iter().filter_map(|(&id, unit)| {
        let is_playing = unit.game.is_some_and(|game| !game.action.is_some_and(GameAction::is_fallen));
        is_inside_target(state, unit.motion.position(), px, py).filter(|_| is_playing).map(|depth| (depth, id))
    });
    let nearest = targeted.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id);
    nearest.or_else(|| {
        let masks = state.assets.masks.as_ref()?;
        let hit = state.hits.first(|hit| matches!(hit.target, Target::Unit(_)) && masks.test(hit, px, py))?;
        if let Target::Unit(id) = hit.target { Some(id) } else { None }
    })
}

fn tile_at(state: &State, x: f32, y: f32) -> Option<(i32, i32, f64)> {
    let (x, y) = state.screen.room_point(x, y);
    state.room.as_ref()?.pick_floor(DVec2::new(x, y))
}

fn team_cursor(state: &State, id: i32) -> Option<Cursor> {
    let playing = state.snow_war.playing.as_ref().filter(|_| state.snow_war.is_running())?;
    let human = playing.game.stage().human(id)?;
    let own = playing.own_human();
    let is_death_match = playing.game.stage().mode == proto::messages::games::GameMode::DeathMatch;
    let team = match own.filter(|own| is_death_match && own.id != human.id && !human.is_ghost()) {
        Some(own) if own.team == 1 => 2,
        Some(_) => 1,
        None => human.team,
    };
    let state = usize::try_from(team - 1).ok().and_then(|index| TEAM_CURSORS.get(index)).copied().unwrap_or(ENABLED);
    let location = super::people::location(human);
    Some(Cursor { location: DVec3::new(location.x.trunc(), location.y.trunc(), 0.0), state })
}

impl Pointer {
    pub fn hover(&mut self, state: &State, x: f32, y: f32) {
        if state.over_ui(x, y) {
            (self.human, self.cursor) = (None, None);
            return;
        }
        let human = human_at(state, x, y);
        let has_entered = human.is_some() && human != self.human;
        self.human = human;
        self.cursor = match tile_at(state, x, y) {
            Some((x, y, z)) => Some(Cursor { location: DVec3::new(f64::from(x), f64::from(y), (z + 0.499).trunc()), state: ENABLED }),
            None if has_entered => human.and_then(|id| team_cursor(state, id)),
            None => self.cursor.filter(|cursor| human.is_some() && cursor.state != ENABLED),
        };
    }

    pub fn draw(&mut self, state: &State, frame: &mut Frame) {
        let (Some(cursor), Some(view), Some(library)) = (self.cursor, state.room.as_ref(), state.assets.peek(CURSOR)) else { return };
        let (Some(sheet), Some((x, y, depth))) = (library.sheet, view.screen(cursor.location)) else { return };
        self.layers.clear();
        let look = FurniState::new(0, cursor.state, 0);
        self.visualizer.layers(CURSOR_KIND, &library.library, view.geometry.scale() as u16, &look, &mut self.layers);
        let center = state.screen.center();
        frame.painter.layers(sheet, [x as f32 + center[0], y as f32 + center[1]], depth, &self.layers, None);
    }
}

pub fn click(ctx: &mut Ctx, x: f32, y: f32) {
    if ctx.state.over_ui(x, y) {
        return;
    }
    let modifiers = ctx.state.modifiers;
    if let Some(id) = human_at(ctx.state, x, y) {
        ctx.state.snow_war.click_human(id, modifiers, ctx.bus);
    } else if let Some((x, y, _)) = tile_at(ctx.state, x, y) {
        ctx.state.snow_war.click_tile(TilePosition { x, y }, modifiers, ctx.bus);
    }
}
