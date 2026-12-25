use glam::DVec3;

use crate::planes::{FloorHole, RoomPlanes, TILE_BLOCKED};

const TO_THE_RIGHT: u16 = 90;
const RECESS: f64 = 2000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub direction: u16,
}

impl Door {
    pub fn tile(&self) -> DVec3 {
        let half = if self.direction == TO_THE_RIGHT { DVec3::new(0.5, 0.0, 0.0) } else { DVec3::new(0.0, 0.5, 0.0) };
        DVec3::new(self.x, self.y, self.z) - half
    }

    pub fn recess(&self) -> DVec3 {
        if self.direction == TO_THE_RIGHT { DVec3::new(-RECESS, 0.0, 0.0) } else { DVec3::new(0.0, -RECESS, 0.0) }
    }
}

#[derive(Debug, Clone)]
pub struct FloorMap {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<i32>,
    pub small: bool,
    pub fixed_walls_height: i32,
    wall_height: Option<f64>,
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
        Self { width, height, tiles, small, fixed_walls_height, wall_height: None }
    }

    pub fn with_wall_height(self, height: f64) -> Self {
        Self { wall_height: Some(height), ..self }
    }

    pub fn get(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            TILE_BLOCKED
        } else {
            self.tiles[y as usize * self.width + x as usize]
        }
    }

    pub fn door(&self, entry: Option<(i32, i32)>) -> Option<Door> {
        let blocked = |x, y| self.get(x, y) == TILE_BLOCKED;
        let (w, h) = (self.width as i32, self.height as i32);
        let mut door = None;
        for y in 0..h {
            for x in 0..w {
                let z = self.get(x, y);
                let inner = (y > 0 && y < h - 1) || (x > 0 && x < w - 1);
                if !inner || z == TILE_BLOCKED || entry.is_some_and(|e| e != (x, y)) {
                    continue;
                }
                let (up, left, down, right) = (blocked(x, y - 1), blocked(x - 1, y), blocked(x, y + 1), blocked(x + 1, y));
                if up && left && down {
                    door = Some(Door { x: x as f64 + 0.5, y: y as f64, z: z as f64, direction: 90 });
                }
                if up && left && right {
                    door = Some(Door { x: x as f64, y: y as f64 + 0.5, z: z as f64, direction: 180 });
                }
            }
        }
        door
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
        if let Some(height) = self.wall_height {
            planes.set_wall_height(height);
        }
        planes.build(self.fixed_walls_height);
        planes
    }
}

pub fn thickness(setting: i32) -> f64 {
    2f64.powi(setting.clamp(-2, 1))
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::geometry::RoomGeometry;
    use crate::planes::PlaneKind;
    use crate::scene::{PlaneShape, object_depth, plane_shapes};

    const MODEL: &str = "xxxxx\rx000x\r0000x\rx000x\rxxxxx\r";

    #[test]
    fn walls_can_have_a_height_of_their_own() {
        let map = FloorMap::parse(MODEL, false, -1);
        assert_eq!(map.planes(1.0, 1.0).wall_height(), 3.6);
        assert_eq!(map.with_wall_height(6.0).planes(1.0, 1.0).wall_height(), 6.0);
    }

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
    fn the_last_door_candidate_wins_and_corners_never_count() {
        let m = FloorMap::parse("xxxxx\r0000x\rx000x\r0000x\rxxxxx\r", false, -1);
        assert_eq!(m.door(None), Some(Door { x: 0.5, y: 3.0, z: 0.0, direction: 90 }));
        assert_eq!(m.door(Some((0, 1))), Some(Door { x: 0.5, y: 1.0, z: 0.0, direction: 90 }));
        let corner = FloorMap::parse("0xx\rx00\rx00\r", false, -1);
        assert_eq!(corner.door(None), None);
    }

    #[test]
    fn whoever_stands_in_the_door_is_in_front_of_its_floor() {
        let doors = [
            ("xxxxxx\rxx000x\rx0000x\rxx000x\rxxxxxx\r", 90),
            ("xxxxx\rx000x\r0000x\rx000x\rxxxxx\r", 90),
            ("xxxxx\rxx0xx\rx000x\rx000x\rxxxxx\r", 180),
            ("xx0xx\rx000x\rx000x\rx000x\rxxxxx\r", 180),
        ];
        for (map, direction) in doors {
            let map = FloorMap::parse(map, false, -1);
            let door = map.door(None).unwrap();
            assert_eq!(door.direction, direction);
            let mut geometry = RoomGeometry::new(64.0);
            geometry.set_displacement(door.tile(), door.recess());
            let standing = object_depth(&geometry, door.tile(), false).unwrap().2 - geometry.depth(DVec3::ZERO);
            let planes = map.planes(1.0, 1.0);
            let on_the_door = |shape: &&PlaneShape| {
                let plane = &planes.planes[shape.index];
                let corner = door.tile() + DVec3::new(0.5, 0.5, 0.0);
                plane.kind == PlaneKind::Floor && plane.normal.z > 0.0 && plane.loc == corner
            };
            let shapes = plane_shapes(&geometry, &planes.planes);
            let floor = shapes.iter().find(on_the_door).unwrap();
            assert!(floor.sort > standing, "{door:?}: {} {standing}", floor.sort);
        }
    }

    #[test]
    fn the_door_mask_cuts_every_wall_it_overlaps() {
        let m = FloorMap::parse("xxxxx\rx000x\r0000x\rx000x\rxxxxx\r", false, -1);
        let d = m.door(None).unwrap();
        let point = glam::DVec3::new(d.x, d.y, d.z);
        let planes = m.planes(1.0, 1.0);
        let holes: Vec<[f32; 4]> =
            planes.planes.iter().filter_map(|p| crate::scene::wall_hole(p, point, 1.0, 86.0 / 32.0, 2.0 / 32.0)).collect();
        assert_eq!(holes.len(), 1);
        let [u0, v0, u1, v1] = holes[0];
        assert!((u1 - u0 - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(v1, 1.0);
        assert!(v0 > 0.0);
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
