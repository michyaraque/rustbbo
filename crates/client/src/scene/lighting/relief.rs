use std::sync::Arc;

use glam::DVec3;
use render::{Relief, ReliefGrid};
use room::heightmap::FloorMap;

const CELLS: usize = 4;
const MOST_TILES: usize = 85;
const LEAST_SPAN: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub middle: DVec3,
    pub half: [f32; 2],
    pub top: f32,
    pub caster: u16,
    pub is_drawn: bool,
}

#[derive(Default)]
pub struct Obstacles {
    known: Vec<Obstacle>,
    floor: Vec<f32>,
    floor_of: Option<(i32, u64)>,
    side: (usize, usize),
    heights: Vec<[f32; 2]>,
    relief: Option<Arc<Relief>>,
}

impl Obstacles {
    pub fn follow(&mut self, room: (i32, u64), map: Option<&FloorMap>, now: &[Obstacle]) -> Option<Arc<Relief>> {
        let map = map?;
        let is_same_floor = self.floor_of == Some(room);
        if !is_same_floor {
            self.lay(map);
            self.floor_of = Some(room);
        }
        if !is_same_floor || self.relief.is_none() || self.known != now {
            self.known.clear();
            self.known.extend_from_slice(now);
            self.relief = Some(Arc::new(self.build()));
        }
        self.relief.clone()
    }

    fn lay(&mut self, map: &FloorMap) {
        let (width, height) = (map.width.min(MOST_TILES), map.height.min(MOST_TILES));
        self.side = (width * CELLS, height * CELLS);
        self.floor.clear();
        for y in 0..self.side.1 {
            let row = (0..self.side.0).map(|x| map.get((x / CELLS) as i32, (y / CELLS) as i32).max(0) as f32);
            self.floor.extend(row);
        }
    }

    fn build(&mut self) -> Relief {
        let (width, height) = self.side;
        self.heights.clear();
        self.heights.extend(self.floor.iter().map(|&floor| [floor; 2]));
        for obstacle in &self.known {
            let range = |middle: f64, half: f32, side: usize| {
                let cell = |at: f32| ((at + 0.5) * CELLS as f32).round().clamp(0.0, side as f32) as usize;
                let from = cell(middle as f32 - half);
                from..cell(middle as f32 + half).max((from + 1).min(side))
            };
            let columns = range(obstacle.middle.x, obstacle.half[0], width);
            for row in range(obstacle.middle.y, obstacle.half[1], height) {
                for cell in &mut self.heights[row * width + columns.start..row * width + columns.end] {
                    cell[0] = cell[0].max(obstacle.top);
                    if !obstacle.is_drawn {
                        cell[1] = cell[1].max(obstacle.top);
                    }
                }
            }
        }
        let lowest = self.floor.iter().copied().fold(0.0, f32::min);
        let span = (self.heights.iter().map(|height| height[0]).fold(0.0, f32::max) - lowest).max(LEAST_SPAN);
        let grid = ReliefGrid { corner: [-0.5; 2], cells_per_tile: CELLS as f32, size: (width as u32, height as u32) };
        Relief::new(grid, lowest, span, &self.heights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn height(relief: &Relief, x: f32, y: f32) -> f32 {
        let cell = |at: f32| ((at + 0.5) * CELLS as f32) as u32;
        relief.everything_at(cell(x), cell(y))
    }

    #[test]
    fn furni_and_steps_rise_over_the_floor() {
        let map = FloorMap::parse("000\r020\r000\r", false, -1);
        let table = Obstacle { middle: DVec3::new(2.0, 0.0, 0.0), half: [0.4; 2], top: 1.0, caster: 0, is_drawn: false };
        let mut obstacles = Obstacles::default();
        let relief = obstacles.follow((1, 0), Some(&map), &[table]).expect("there is a floor");
        assert!((height(&relief, 1.0, 1.0) - 2.0).abs() < 0.05 && (height(&relief, 2.0, 0.0) - 1.0).abs() < 0.05);
        assert_eq!(height(&relief, 0.0, 2.0), 0.0);
        let again = obstacles.follow((1, 0), Some(&map), &[table]).expect("there is a floor");
        assert!(Arc::ptr_eq(&relief, &again), "nothing moved");
        let empty = obstacles.follow((1, 0), Some(&map), &[]).expect("there is a floor");
        assert_eq!(height(&empty, 2.0, 0.0), 0.0);
    }
}
