use crate::planes::{FloorHole, RoomPlanes, TILE_BLOCKED};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub direction: u16,
}

#[derive(Debug, Clone)]
pub struct FloorMap {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<i32>,
    pub small: bool,
    pub fixed_walls_height: i32,
}

impl FloorMap {
    pub fn parse(map: &str, small: bool, fixed_walls_height: i32) -> Self {
        let mut rows: Vec<&str> = map.split('\r').map(|r| r.trim_matches('\n')).collect();
        if rows.last().is_some_and(|r| r.is_empty()) {
            rows.pop();
        }
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        let height = rows.len();
        let mut tiles = vec![TILE_BLOCKED; width * height];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                tiles[y * width + x] = match ch {
                    'x' | 'X' => TILE_BLOCKED,
                    c => c.to_digit(36).map_or(0, |d| d as i32),
                };
            }
        }
        Self { width, height, tiles, small, fixed_walls_height }
    }

    pub fn get(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            TILE_BLOCKED
        } else {
            self.tiles[y as usize * self.width + x as usize]
        }
    }

    pub fn door(&self, entry: Option<(i32, i32)>) -> Option<Door> {
        let blocked = |x, y| self.get(x, y) < 0;
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let h = self.get(x, y);
                if h < 0 || entry.is_some_and(|e| e != (x, y)) {
                    continue;
                }
                let (up, left, down, right) = (blocked(x, y - 1), blocked(x - 1, y), blocked(x, y + 1), blocked(x + 1, y));
                if up && left && down {
                    return Some(Door { x: x as f64 + 0.5, y: y as f64, z: h as f64, direction: 90 });
                }
                if up && left && right {
                    return Some(Door { x: x as f64, y: y as f64 + 0.5, z: h as f64, direction: 180 });
                }
            }
        }
        None
    }

    pub fn planes(&self, wall_thickness: f64, floor_thickness: f64) -> RoomPlanes {
        self.planes_with_holes(wall_thickness, floor_thickness, &[])
    }

    pub fn planes_with_holes(&self, wall_thickness: f64, floor_thickness: f64, holes: &[FloorHole]) -> RoomPlanes {
        let mut planes = RoomPlanes::new(self.width, self.height);
        planes.wall_thickness = wall_thickness;
        planes.floor_thickness = floor_thickness;
        for y in 0..self.height {
            for x in 0..self.width {
                planes.set_tile(x as i32, y as i32, self.tiles[y * self.width + x]);
            }
        }
        planes.set_holes(holes);
        planes.build(self.fixed_walls_height);
        planes
    }
}

pub fn thickness(setting: i32) -> f64 {
    2f64.powi(setting.clamp(-2, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planes::PlaneKind;

    const MODEL: &str = "xxxxx\rx000x\r0000x\rx000x\rxxxxx\r";

    #[test]
    fn parses_and_finds_door() {
        let m = FloorMap::parse(MODEL, false, -1);
        assert_eq!((m.width, m.height), (5, 5));
        assert_eq!(m.get(0, 2), 0);
        assert_eq!(m.get(0, 0), TILE_BLOCKED);
        assert_eq!(FloorMap::parse("x1a\r", false, -1).tiles, vec![TILE_BLOCKED, 1, 10]);
        assert_eq!(m.door(None), Some(Door { x: 0.5, y: 2.0, z: 0.0, direction: 90 }));
    }

    #[test]
    fn builds_floor_and_walls() {
        let m = FloorMap::parse(MODEL, false, -1);
        let planes = m.planes(1.0, 1.0);
        let count = |k| planes.planes.iter().filter(|p| p.kind == k).count();
        assert!(count(PlaneKind::Floor) >= 2, "room floor plus door tile");
        assert!(count(PlaneKind::Wall) > 0);
        assert_eq!(count(PlaneKind::Landscape), 4);
        let top = planes.planes.iter().filter(|p| p.kind == PlaneKind::Floor && p.normal.z > 0.0).count();
        assert!(top >= 2);
    }

    #[test]
    fn floor_holes_cut_the_floor_and_inverted_holes_keep_only_their_area() {
        let m = FloorMap::parse("xxxxxx\rx0000x\rx0000x\rx0000x\rxxxxxx\r", false, -1);
        let area = |planes: &RoomPlanes| {
            planes
                .planes
                .iter()
                .filter(|p| p.kind == PlaneKind::Floor && p.normal.z > 0.0)
                .map(|p| p.left.length() * p.right.length())
                .sum::<f64>()
        };
        let hole = FloorHole { id: 1, x: 1, y: 1, width: 2, height: 3, invert: false };
        assert_eq!(area(&m.planes(1.0, 1.0)), 12.0);
        assert_eq!(area(&m.planes_with_holes(1.0, 1.0, &[hole])), 6.0);
        assert_eq!(area(&m.planes_with_holes(1.0, 1.0, &[FloorHole { invert: true, ..hole }])), 6.0);
        let both = [FloorHole { invert: true, ..hole }, FloorHole { id: 2, x: 1, y: 1, width: 1, height: 1, invert: false }];
        assert_eq!(area(&m.planes_with_holes(1.0, 1.0, &both)), 5.0);
    }

    #[test]
    fn stairs_split_into_sloped_planes() {
        let m = FloorMap::parse("xxxxx\rx110x\r0000x\rx000x\rxxxxx\r", false, -1);
        let planes = m.planes(1.0, 1.0);
        assert!(planes.planes.iter().any(|p| p.kind == PlaneKind::Floor && p.loc.z.fract() != 0.0));
    }
}
