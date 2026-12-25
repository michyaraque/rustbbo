use glam::DVec3;

use super::Unit;
use crate::engine::pick::Target;
use crate::modules::game_room::RoomView;
use crate::scene::dressing::Dressing;
use crate::wired::cinematic::Cinematic;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub at: [f32; 2],
    pub depth: f64,
    pub light: u8,
    pub place: DVec3,
}

pub struct Stage<'a> {
    pub view: &'a RoomView,
    pub cinematic: &'a Cinematic,
    pub dressing: &'a Dressing,
    pub center: [f32; 2],
    pub time_ms: f64,
}

impl Stage<'_> {
    pub fn unit(&self, unit: &Unit) -> Option<Spot> {
        if self.dressing.hides(Target::Unit(unit.info.index)) {
            return None;
        }
        let place = unit.motion.position();
        let (x, y, depth) = self.view.screen(place)?;
        let depth = unit.arrival.behind_earlier(depth);
        Some(Spot { light: self.cinematic.light(Target::Unit(unit.info.index), [x, y]), ..self.spot(x, y, depth, place) })
    }

    pub fn tile(&self, (x, y): (i32, i32)) -> Option<(DVec3, Spot)> {
        let location = DVec3::new(f64::from(x), f64::from(y), self.view.room_tile_height(x, y)?);
        let (sx, sy, depth) = self.view.screen(location)?;
        Some((location, self.spot(sx, sy, depth, location)))
    }

    fn spot(&self, x: f64, y: f64, depth: f64, place: DVec3) -> Spot {
        Spot { at: [x as f32 + self.center[0], y as f32 + self.center[1]], depth, light: 0, place }
    }
}
