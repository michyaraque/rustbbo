use glam::DVec3;

use crate::host::State;
use crate::modules::game_avatar::Unit;
use crate::modules::game_furni::moving::oriented;
use crate::modules::game_room::RoomView;
use crate::scene::path::{Grid, most_direct};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Free,
    Seat,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    surface: Surface,
    height: f64,
    top: f64,
    is_taken: bool,
}

fn standing(unit: &Unit) -> (i32, i32) {
    let at = unit.motion.position().round();
    (at.x as i32, at.y as i32)
}

struct Ground {
    width: i32,
    spots: Vec<Option<Spot>>,
}

impl Ground {
    fn of(view: &RoomView, state: &State) -> Option<Self> {
        let known = &state.boot.as_ref()?.gamedata.furnidata;
        let (width, height) = view.size();
        let tiles = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let spots = tiles.map(|(x, y)| {
            let height = view.room_tile_height(x, y)?.max(view.tile_height(x, y));
            Some(Spot { surface: Surface::Free, height, top: f64::MIN, is_taken: false })
        });
        let mut ground = Self { width, spots: spots.collect() };
        for furni in state.furni.floor.values() {
            let object = &furni.object;
            let Some(kind) = known.floor(object.type_id) else { continue };
            let surface = match kind {
                kind if kind.canstandon => Surface::Free,
                kind if kind.cansiton || kind.canlayon => Surface::Seat,
                _ => Surface::Blocked,
            };
            let (across, along) = oriented((kind.xdim.into(), kind.ydim.into()), object.direction);
            for (x, y) in (0..along).flat_map(|y| (0..across).map(move |x| (object.x + x, object.y + y))) {
                ground.cover((x, y), surface, object.z);
            }
        }
        for unit in state.units.map.values() {
            if let Some(spot) = ground.spot_mut(standing(unit)) {
                spot.is_taken = true;
            }
        }
        Some(ground)
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        (x >= 0 && x < self.width && y >= 0).then_some((y * self.width + x) as usize)
    }

    fn spot(&self, at: (i32, i32)) -> Option<Spot> {
        *self.spots.get(self.index(at)?)?
    }

    fn spot_mut(&mut self, at: (i32, i32)) -> Option<&mut Spot> {
        let index = self.index(at)?;
        self.spots.get_mut(index)?.as_mut()
    }

    fn leave(&mut self, at: (i32, i32)) {
        if let Some(spot) = self.spot_mut(at) {
            spot.is_taken = false;
        }
    }

    fn cover(&mut self, at: (i32, i32), surface: Surface, z: f64) {
        let Some(spot) = self.spot_mut(at).filter(|spot| z >= spot.top) else { return };
        if z > spot.top || surface != Surface::Free {
            spot.surface = surface;
        }
        spot.top = z;
        if surface == Surface::Seat {
            spot.height = z;
        }
    }
}

impl Grid for Ground {
    fn height(&self, x: i32, y: i32) -> Option<f64> {
        self.spot((x, y)).map(|spot| spot.height)
    }

    fn walkable(&self, x: i32, y: i32, goal: (i32, i32)) -> bool {
        self.spot((x, y)).is_some_and(|spot| match spot.surface {
            _ if spot.is_taken => false,
            Surface::Free => true,
            Surface::Seat => goal == (x, y),
            Surface::Blocked => false,
        })
    }
}

pub fn way(state: &State, from: (i32, i32), goal: (i32, i32)) -> Vec<(i32, i32)> {
    let ground = state.room.as_ref().and_then(|view| Ground::of(view, state));
    ground.and_then(|ground| most_direct(&ground, from, goal)).unwrap_or_default()
}

pub fn way_of(state: &State, index: i32, goal: (i32, i32)) -> Vec<(i32, i32)> {
    let Some((view, unit)) = state.room.as_ref().zip(state.units.get(index)) else { return Vec::new() };
    let Some(mut ground) = Ground::of(view, state) else { return Vec::new() };
    ground.leave(standing(unit));
    most_direct(&ground, unit.next_tile(), goal).unwrap_or_default()
}

pub fn places(state: &State, way: &[(i32, i32)]) -> Vec<DVec3> {
    let Some(view) = &state.room else { return Vec::new() };
    let Some(ground) = Ground::of(view, state) else { return Vec::new() };
    let places = way.iter().map_while(|&(x, y)| Some(DVec3::new(f64::from(x), f64::from(y), ground.height(x, y)?)));
    places.map(|place| view.fixed_user_location(place)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_step(ground: &Ground, from: (i32, i32), goal: (i32, i32)) -> Option<(i32, i32)> {
        most_direct(ground, from, goal)?.first().copied()
    }

    fn flat(width: i32) -> Ground {
        let spot = Some(Spot { surface: Surface::Free, height: 0.0, top: f64::MIN, is_taken: false });
        Ground { width, spots: vec![spot; (width * width) as usize] }
    }

    #[test]
    fn it_goes_around_what_cannot_be_walked() {
        let mut ground = flat(6);
        assert_eq!(first_step(&ground, (0, 0), (5, 2)), Some((1, 1)));
        assert_eq!(first_step(&ground, (0, 0), (5, 0)), Some((1, 0)));
        ground.cover((1, 0), Surface::Blocked, 0.0);
        assert_eq!(first_step(&ground, (0, 0), (2, 0)), Some((0, 1)));
        ground.cover((0, 1), Surface::Blocked, 0.0);
        assert_eq!(first_step(&ground, (0, 0), (2, 0)), None);
    }

    #[test]
    fn a_seat_is_only_walked_to_sit_on_it_and_what_is_on_top_decides() {
        let mut ground = flat(6);
        ground.cover((1, 0), Surface::Seat, 0.0);
        assert_eq!(first_step(&ground, (0, 0), (1, 0)), Some((1, 0)));
        assert_ne!(first_step(&ground, (0, 0), (2, 0)), Some((1, 0)));
        ground.cover((1, 0), Surface::Free, 1.0);
        ground.cover((1, 0), Surface::Blocked, 0.5);
        assert!(ground.walkable(1, 0, (2, 0)));
    }
}
