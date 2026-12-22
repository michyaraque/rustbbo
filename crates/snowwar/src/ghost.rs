use crate::grid::{HALF_TILE_WIDTH, TILE_WIDTH};
use crate::location::Location;

const REMEMBERED_TURNS: usize = 8;
const GHOST_DISTANCE: i64 = TILE_WIDTH + HALF_TILE_WIDTH;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GhostMode {
    #[default]
    Disabled,
    OnSchedule,
    Immediate,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct GhostTrail {
    turns: [Option<(i32, Location)>; REMEMBERED_TURNS],
}

impl GhostTrail {
    pub fn record(&mut self, turn: i32, location: Location) {
        self.turns[turn.rem_euclid(REMEMBERED_TURNS as i32) as usize] = Some((turn, location));
    }

    pub fn forget(&mut self, turn: i32) {
        self.turns.iter_mut().for_each(|entry| *entry = entry.filter(|(recorded, _)| *recorded != turn));
    }

    pub fn was_near(&self, turn: i32, location: Location) -> bool {
        let near = |(recorded, past): &(i32, Location)| *recorded == turn && past.is_within(location, GHOST_DISTANCE);
        self.turns.iter().flatten().any(near)
    }
}
