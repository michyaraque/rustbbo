use glam::DVec3;
use room::furni::Layer;
use room::scene::WallSpot;

use crate::host::{Placement, State};

const GHOST_ALPHA: f32 = 0.5;
const LOOK_THROUGH_ALPHA: f32 = 0.2;
const DEGREES_PER_DIRECTION: i32 = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorGhost {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl FloorGhost {
    pub fn wire_direction(self) -> i32 {
        wire_direction(self.direction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PurchaseSpot {
    Floor { location: DVec3, direction: i32 },
    Wall(WallSpot),
    Surface,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PurchaseGhost {
    pub class: String,
    pub spot: PurchaseSpot,
}

pub fn wire_direction(degrees: i32) -> i32 {
    (degrees / DEGREES_PER_DIRECTION).rem_euclid(8)
}

pub fn purchase_spot(state: &State, floor: Option<(i32, i32)>, on_wall: bool) -> Option<PurchaseSpot> {
    match state.placing? {
        Placement::Purchase { wall: true, .. } => state.hover_wall.map(PurchaseSpot::Wall),
        Placement::Purchase { wall: false, .. } => {
            floor_ghost(state).filter(|ghost| floor == Some((ghost.x, ghost.y)))?;
            let preview = state.furni.placing.as_ref()?;
            Some(PurchaseSpot::Floor { location: preview.location, direction: preview.direction })
        }
        Placement::PurchaseSurface(_) => (floor.is_some() || on_wall).then_some(PurchaseSpot::Surface),
        _ => None,
    }
}

pub fn insert_class(state: &State) -> Option<&str> {
    match state.placing? {
        Placement::Purchase { .. } | Placement::Inventory { .. } => Some(&state.placing_class),
        placement => {
            let insert = placement.insert()?;
            let furnidata = &state.boot.as_ref()?.gamedata.furnidata;
            let kind = if insert.wall { furnidata.wall(insert.type_id) } else { furnidata.floor(insert.type_id) };
            kind.map(|kind| &*kind.classname)
        }
    }
}

pub fn floor_ghost(state: &State) -> Option<FloorGhost> {
    let preview = state.furni.placing.as_ref().filter(|p| p.valid)?;
    Some(FloorGhost { x: preview.location.x.trunc() as i32, y: preview.location.y.trunc() as i32, direction: preview.direction })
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlacementSession {
    active: bool,
}

impl PlacementSession {
    pub fn begin(&mut self) {
        self.active = true;
    }

    pub fn forget(&mut self) {
        self.active = false;
    }

    pub fn finished(&mut self, still_placing: bool) -> bool {
        let finished = self.active && !still_placing;
        if finished {
            self.active = false;
        }
        finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_finishes_once_when_its_placement_is_gone() {
        let mut session = PlacementSession::default();
        assert!(!session.finished(false));
        session.begin();
        assert!(!session.finished(true));
        assert!(session.finished(false));
        assert!(!session.finished(false));
        session.begin();
        session.forget();
        assert!(!session.finished(false));
    }
}
