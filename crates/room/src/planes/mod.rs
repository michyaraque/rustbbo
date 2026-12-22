mod floors;
#[cfg(test)]
mod tests;
mod walls;

use std::ops::Range;

use glam::DVec3;

use floors::{add_tile_types, expand, find_entrance, pad, unpad};

pub const TILE_BLOCKED: i32 = -110;
pub const TILE_HOLE: i32 = -100;
pub(super) const FLOOR_THICKNESS: f64 = 0.25;
pub(super) const WALL_THICKNESS: f64 = 0.25;
pub(super) const MAX_WALL_ADDITIONAL_HEIGHT: f64 = 20.0;

const CELLS_PER_TILE: i32 = 4;

pub(super) const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
pub(super) const NORMALS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

pub(super) fn v2(p: (i32, i32)) -> DVec3 {
    DVec3::new(p.0 as f64, p.1 as f64, 0.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneKind {
    Floor,
    Wall,
    Landscape,
}

#[derive(Debug, Clone)]
pub struct PlaneData {
    pub kind: PlaneKind,
    pub loc: DVec3,
    pub left: DVec3,
    pub right: DVec3,
    pub normal: DVec3,
    pub secondary: Vec<DVec3>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorHole {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub invert: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub length: i32,
}

pub(super) struct Cells {
    pub(super) columns: Range<usize>,
    pub(super) rows: Range<usize>,
}

impl Cells {
    const ALL: Self = Self { columns: 0..usize::MAX, rows: 0..usize::MAX };

    fn of(area: TileArea) -> Self {
        let span = |start: i32, length: i32| {
            let cell = |tile: i32| tile.saturating_mul(CELLS_PER_TILE).max(0) as usize;
            cell(start)..cell(start.saturating_add(length))
        };
        Self { columns: span(area.x, area.width), rows: span(area.y, area.length) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Point {
    pub(super) x: i32,
    pub(super) y: i32,
}

pub struct RoomPlanes {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) tiles: Vec<i32>,
    pub(super) min: Point,
    pub(super) max: Point,
    pub(super) wall_height_value: f64,
    pub(super) fixed_wall_height: i32,
    pub(super) floor_height: f64,
    pub(super) wall_top: f64,
    pub wall_thickness: f64,
    pub floor_thickness: f64,
    pub planes: Vec<PlaneData>,
    pub(super) holes: Vec<bool>,
    expanded: Vec<Vec<i32>>,
}

impl RoomPlanes {
    pub fn new(width: usize, height: usize) -> Self {
        let (w, h) = (width as i32, height as i32);
        Self {
            width: w,
            height: h,
            tiles: vec![TILE_BLOCKED; width * height],
            min: Point { x: w, y: h },
            max: Point { x: -1, y: -1 },
            wall_height_value: 3.6,
            fixed_wall_height: -1,
            floor_height: 0.0,
            wall_top: 0.0,
            wall_thickness: 1.0,
            floor_thickness: 1.0,
            planes: Vec::new(),
            holes: Vec::new(),
            expanded: Vec::new(),
        }
    }

    pub fn area_planes(&mut self, area: TileArea) -> Vec<PlaneData> {
        let expanded = std::mem::take(&mut self.expanded);
        let planes = std::mem::take(&mut self.planes);
        self.extract_planes(&expanded, Cells::of(area));
        self.expanded = expanded;
        std::mem::replace(&mut self.planes, planes)
    }

    pub fn set_holes(&mut self, holes: &[FloorHole]) {
        self.holes.clear();
        if holes.is_empty() {
            return;
        }
        let inverted = holes.iter().any(|h| h.invert);
        self.holes.resize((self.width * self.height).max(0) as usize, inverted);
        for invert in [true, false] {
            for h in holes.iter().filter(|h| h.invert == invert) {
                let (x0, x1) = (h.x.max(0), (h.x + h.width - 1).min(self.width - 1));
                let (y0, y1) = (h.y.max(0), (h.y + h.height - 1).min(self.height - 1));
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        self.holes[(y * self.width + x) as usize] = !invert;
                    }
                }
            }
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }
    pub fn height(&self) -> i32 {
        self.height
    }
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        (self.min.x, self.min.y, self.max.x, self.max.y)
    }

    pub fn floor_height(&self) -> f64 {
        if self.fixed_wall_height != -1 { self.fixed_wall_height as f64 } else { self.floor_height }
    }

    pub fn set_wall_height(&mut self, height: f64) {
        self.wall_height_value = height.max(0.0);
    }

    pub fn wall_height(&self) -> f64 {
        if self.fixed_wall_height != -1 { self.fixed_wall_height as f64 + 3.6 } else { self.wall_height_value }
    }

    pub(super) fn raw(&self, x: i32, y: i32) -> i32 {
        if x < 0 || x >= self.width || y < 0 || y >= self.height { TILE_BLOCKED } else { self.tiles[(y * self.width + x) as usize] }
    }

    pub fn tile(&self, x: i32, y: i32) -> i32 {
        self.raw(x, y).abs()
    }

    pub fn legacy_height(&self, x: i32, y: i32) -> f64 {
        match self.raw(x, y) {
            h if h >= 0 => h as f64,
            _ if x < 0 || y < 0 || x >= self.width || y >= self.height => 0.0,
            _ => self.wall_top,
        }
    }

    pub fn set_tile(&mut self, x: i32, y: i32, h: i32) {
        if x < 0 || x >= self.width || y < 0 || y >= self.height {
            return;
        }
        self.tiles[(y * self.width + x) as usize] = h;
        if h >= 0 {
            self.min.x = self.min.x.min(x);
            self.max.x = self.max.x.max(x);
            self.min.y = self.min.y.min(y);
            self.max.y = self.max.y.max(y);
            return;
        }
        if x == self.min.x || x == self.max.x {
            let used = (self.min.y..self.max.y).any(|o| self.raw(x, o) >= 0);
            if !used {
                if x == self.min.x {
                    self.min.x += 1;
                }
                if x == self.max.x {
                    self.max.x -= 1;
                }
            }
        }
        if y == self.min.y || y == self.max.y {
            let used = (self.min.x..self.max.x).any(|o| self.tile(o, y) >= 0);
            if !used {
                if y == self.min.y {
                    self.min.y += 1;
                }
                if y == self.max.y {
                    self.max.y -= 1;
                }
            }
        }
    }

    pub(super) fn rows(&self) -> Vec<Vec<i32>> {
        self.tiles.chunks(self.width.max(1) as usize).map(<[i32]>::to_vec).collect()
    }

    pub fn build(&mut self, fixed_wall_height: i32) {
        self.fixed_wall_height = fixed_wall_height;
        self.planes.clear();
        let entrance = find_entrance(&self.rows());
        for i in 0..self.holes.len() {
            if self.holes[i] {
                let w = self.width.max(1);
                self.set_tile(i as i32 % w, i as i32 / w, TILE_HOLE);
            }
        }
        let mut entrance_height = 0;
        if let Some(e) = entrance {
            entrance_height = self.tile(e.x, e.y);
            self.set_tile(e.x, e.y, TILE_BLOCKED);
        }
        self.floor_height = self.tiles.iter().copied().max().unwrap_or(0).max(0) as f64;
        self.create_walls();
        let mut rows = self.rows();
        pad(&mut rows);
        add_tile_types(&mut rows);
        unpad(&mut rows);
        let expanded = expand(&rows);
        self.extract_planes(&expanded, Cells::ALL);
        self.expanded = expanded;
        if let Some(e) = entrance {
            self.set_tile(e.x, e.y, entrance_height);
            self.add_floor(
                DVec3::new(e.x as f64 + 0.5, e.y as f64 + 0.5, entrance_height as f64),
                DVec3::new(-1.0, 0.0, 0.0),
                DVec3::new(0.0, -1.0, 0.0),
                [false; 4],
            );
        }
    }
}
