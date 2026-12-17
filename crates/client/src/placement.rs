use assets::gamedata::{Gamedata, base_class};
use room::furni::{Layer, footprint};

use crate::host::State;

const GHOST_ALPHA: f32 = 0.5;
const LOOK_THROUGH_ALPHA: f32 = 0.2;
const DIRECTION_SCALE: u16 = 64;
const DEGREES_PER_DIRECTION: i32 = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorGhost {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl FloorGhost {
    pub fn wire_direction(self) -> i32 {
        self.direction / DEGREES_PER_DIRECTION
    }
}

pub fn first_direction(state: &State, class: &str) -> i32 {
    state
        .assets
        .peek(base_class(class))
        .and_then(|l| l.library.furni.as_ref())
        .and_then(|m| m.size(DIRECTION_SCALE))
        .and_then(|s| s.allowed_degrees().first().copied())
        .unwrap_or(0)
}

pub fn floor_ghost(state: &State, gamedata: &Gamedata, type_id: i32) -> Option<FloorGhost> {
    let (x, y) = state.hover_tile?;
    let view = state.room.as_ref()?;
    let kind = gamedata.furnidata.floor(type_id)?;
    let direction = first_direction(state, &kind.classname);
    let (width, length) = footprint(kind.xdim, kind.ydim, direction);
    view.can_place(x, y, width, length).then_some(FloorGhost { x, y, direction })
}

pub fn look_through(layers: &mut [Layer]) {
    for l in layers {
        l.alpha = (l.alpha as f32 * LOOK_THROUGH_ALPHA) as u8;
    }
}

pub fn fade(layers: &mut [Layer]) {
    for l in layers {
        l.alpha = (l.alpha as f32 * GHOST_ALPHA).round() as u8;
    }
}
