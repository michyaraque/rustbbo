use assets::furni::{FurniModel, rotate_direction};
use glam::DVec3;

use crate::modules::game_room::RoomView;

const CUSTOM_STACK_HEIGHT: &str = "furniture_custom_stack_height";
pub const PLACEMENT_ORIGIN: DVec3 = DVec3::new(-100.0, -100.0, 0.0);

#[derive(Debug, Clone, PartialEq)]
pub struct FurniMove {
    pub id: i32,
    pub origin: DVec3,
    pub origin_direction: i32,
    pub location: DVec3,
    pub direction: i32,
    pub valid: bool,
    size: (i32, i32),
    directions: Vec<i32>,
    always_stackable: bool,
    applied: Option<Option<(i32, i32)>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveTarget {
    pub location: DVec3,
    pub direction: i32,
    pub valid: bool,
}

fn positive(v: f32) -> i32 {
    (v as i32).max(1)
}

pub fn oriented((w, l): (i32, i32), degrees: i32) -> (i32, i32) {
    match (degrees + 45).rem_euclid(360) / 90 {
        1 | 3 => (l, w),
        _ => (w, l),
    }
}

fn tile_of(location: DVec3) -> (i32, i32) {
    (location.x.trunc() as i32, location.y.trunc() as i32)
}

impl FurniMove {
    pub fn start(id: i32, origin: DVec3, direction: i32, model: &FurniModel) -> Self {
        let mut directions: Vec<i32> = model.directions.iter().map(|&d| d as i32).collect();
        directions.sort_unstable();
        Self {
            id,
            origin,
            origin_direction: direction,
            location: origin,
            direction,
            valid: false,
            size: (positive(model.dimensions[0]), positive(model.dimensions[1])),
            directions,
            always_stackable: &*model.logic_type == CUSTOM_STACK_HEIGHT,
            applied: None,
        }
    }

    pub fn place(id: i32, requested: i32, model: &FurniModel) -> Self {
        let mut preview = Self::start(id, PLACEMENT_ORIGIN, 0, model);
        if let Some(&first) = preview.directions.first() {
            let direction = if preview.directions.contains(&requested) { requested } else { first };
            preview.origin_direction = direction;
            preview.direction = direction;
        }
        preview
    }

    pub fn needs_update(&self, hover: Option<(i32, i32)>) -> bool {
        self.applied != Some(hover)
    }

    fn validate(&self, view: &RoomView, tile: (i32, i32), direction: i32) -> Option<DVec3> {
        if tile == tile_of(self.origin) && direction == self.origin_direction {
            return Some(self.origin);
        }
        let size = oriented(self.size, direction);
        let old = oriented(self.size, self.origin_direction);
        view.validate_location(tile, size, tile_of(self.origin), old, self.always_stackable)
            .then(|| DVec3::new(tile.0 as f64, tile.1 as f64, view.tile_height(tile.0, tile.1)))
    }

    pub fn target(&self, view: &RoomView, hover: Option<(i32, i32)>) -> MoveTarget {
        if let Some(tile) = hover {
            if let Some(location) = self.validate(view, tile, self.origin_direction) {
                return MoveTarget { location, direction: self.origin_direction, valid: true };
            }
            let next = rotate_direction(&self.directions, self.origin_direction, true);
            if let Some(location) = self.validate(view, tile, next) {
                return MoveTarget { location, direction: next, valid: true };
            }
        }
        MoveTarget { location: self.origin, direction: self.origin_direction, valid: false }
    }

    pub fn apply(&mut self, hover: Option<(i32, i32)>, target: MoveTarget) {
        self.applied = Some(hover);
        self.location = target.location;
        self.direction = target.direction;
        self.valid = target.valid;
    }

    pub fn rotate(&mut self, view: &RoomView, forward: bool) -> bool {
        let next = rotate_direction(&self.directions, self.direction, forward);
        if next == self.direction {
            return false;
        }
        let tile = tile_of(self.location);
        let fits = next % 180 == self.direction % 180
            || view.validate_location_at(
                tile,
                oriented(self.size, next),
                tile,
                oriented(self.size, self.direction),
                self.always_stackable,
                Some(self.location.z),
            );
        if !fits {
            return false;
        }
        self.direction = next;
        self.origin = self.location;
        self.origin_direction = next;
        self.applied = None;
        true
    }
}
