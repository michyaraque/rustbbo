use room::furni::Layer;

use crate::host::State;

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
        (self.direction / DEGREES_PER_DIRECTION).rem_euclid(8)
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
