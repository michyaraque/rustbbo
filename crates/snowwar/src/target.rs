use crate::direction::Direction8;
use crate::grid::{TILE_WIDTH, TilePosition};
use crate::location::Location;
use crate::snowball::Snowball;
use proto::messages::games::{SnowmanData, SnowmanOutcome, TreeData};

const RADIUS: i64 = TILE_WIDTH - Snowball::RADIUS - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tree {
    pub id: i32,
    pub fuse_object_id: i32,
    pub hits: i32,
    pub maximum_hits: i32,
    pub height: i32,
    pub direction: Direction8,
    pub(crate) tile: TilePosition,
    pub(crate) active: bool,
}

impl Tree {
    pub(crate) fn new(data: &TreeData, tile: TilePosition) -> Self {
        Self {
            id: data.id,
            fuse_object_id: data.fuse_object_id,
            hits: data.hits,
            maximum_hits: data.maximum_hits,
            height: data.height,
            direction: Direction8::from_index(data.direction).unwrap_or(Direction8::SouthEast),
            tile,
            active: true,
        }
    }

    pub(crate) fn is_standing(&self) -> bool {
        self.hits < self.maximum_hits
    }

    pub(crate) fn radius(&self) -> i64 {
        if self.is_standing() { RADIUS } else { 0 }
    }

    pub(crate) fn variables(&self) -> [i64; 8] {
        let location = self.tile.location();
        [
            self.id.into(),
            location.x,
            location.y,
            self.direction.index().into(),
            self.height.into(),
            self.fuse_object_id.into(),
            self.maximum_hits.into(),
            self.hits.into(),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snowman {
    pub id: i32,
    pub location: Location,
    pub direction: Direction8,
    pub height: i32,
    pub hit_points: i32,
    pub maximum_hit_points: i32,
    pub current_wave: i32,
    pub total_waves: i32,
    pub enemies_remaining: i32,
    pub outcome: SnowmanOutcome,
    pub(crate) active: bool,
}

impl Snowman {
    pub(crate) const RADIUS: i64 = RADIUS;

    pub(crate) fn new(data: &SnowmanData) -> Self {
        let variables = &data.variables;
        Self {
            id: variables.id,
            location: Location::flat(variables.x, variables.y),
            direction: Direction8::from_index(variables.direction).unwrap_or(Direction8::SouthEast),
            height: variables.collision_height,
            hit_points: variables.hit_points,
            maximum_hit_points: variables.maximum_hit_points,
            current_wave: variables.current_wave,
            total_waves: variables.total_waves,
            enemies_remaining: variables.enemies_remaining,
            outcome: data.outcome,
            active: true,
        }
    }

    fn is_pending(&self) -> bool {
        self.outcome == SnowmanOutcome::Pending
    }

    pub(crate) fn start_wave(&mut self, wave: i32, enemies: i32) -> bool {
        let previous = self.current_wave;
        if self.is_pending() && i64::from(wave) == i64::from(previous) + 1 && self.enemies_remaining == 0 {
            self.hit_points = self.maximum_hit_points;
            self.current_wave = wave;
            self.enemies_remaining = enemies;
        }
        self.current_wave != previous
    }

    pub(crate) fn enemy_defeated(&mut self) {
        if self.enemies_remaining > 0 {
            self.enemies_remaining -= 1;
        }
    }

    pub(crate) fn resolve_outcome(&mut self) {
        if !self.is_pending() {
            return;
        }
        if self.hit_points <= 0 {
            self.outcome = SnowmanOutcome::Destroyed;
        } else if self.current_wave == self.total_waves && self.enemies_remaining == 0 {
            self.outcome = SnowmanOutcome::Defended;
        }
    }

    pub(crate) fn finish(&mut self, outcome: SnowmanOutcome) {
        if self.is_pending() {
            self.outcome = outcome;
        }
    }

    pub(crate) fn take_hit(&mut self) {
        if self.is_pending() && self.hit_points > 0 {
            self.hit_points -= 1;
        }
    }

    pub(crate) fn variables(&self) -> [i64; 11] {
        [
            self.id.into(),
            self.location.x,
            self.location.y,
            self.direction.index().into(),
            self.height.into(),
            self.maximum_hit_points.into(),
            self.hit_points.into(),
            self.current_wave.into(),
            self.total_waves.into(),
            self.enemies_remaining.into(),
            self.outcome.to_wire().into(),
        ]
    }
}
