use glam::{DVec2, DVec3};

use crate::geometry::RoomGeometry;
use crate::planes::{PlaneData, PlaneKind};

const OVER_ITS_PLANE: f64 = 0.01;

#[derive(Debug, Clone, Copy)]
pub struct PlaneShape {
    pub index: usize,
    pub kind: PlaneKind,
    pub origin: [f32; 2],
    pub axis_u: [f32; 2],
    pub axis_v: [f32; 2],
    pub width: f32,
    pub height: f32,
    pub sort: f64,
    pub color: u32,
    pub normal: DVec3,
    pub left_len: f64,
    pub right_len: f64,
    pub floor_offset: [f64; 2],
}

impl PlaneShape {
    pub fn part(&self, u0: f32, v0: f32, u1: f32, v1: f32) -> PlaneShape {
        let at = |u: f32, v: f32| {
            [self.origin[0] + self.axis_u[0] * u + self.axis_v[0] * v, self.origin[1] + self.axis_u[1] * u + self.axis_v[1] * v]
        };
        let o = at(u0, v0);
        let (a, b) = (at(u1, v0), at(u0, v1));
        PlaneShape {
            origin: o,
            axis_u: [a[0] - o[0], a[1] - o[1]],
            axis_v: [b[0] - o[0], b[1] - o[1]],
            width: self.width * (u1 - u0),
            height: self.height * (v1 - v0),
            left_len: self.left_len * (u1 - u0) as f64,
            right_len: self.right_len * (v1 - v0) as f64,
            ..*self
        }
    }
}

pub fn wall_hole(p: &PlaneData, point: DVec3, width_units: f64, above_units: f64, below_units: f64) -> Option<[f32; 4]> {
    if p.kind != PlaneKind::Wall || p.right.x != 0.0 || p.right.y != 0.0 {
        return None;
    }
    let n = p.normal.normalize_or_zero();
    if (point - p.loc).dot(n).abs() > 0.01 {
        return None;
    }
    let rel = point - p.loc;
    let a = rel.dot(p.left) / p.left.length_squared();
    let b = rel.z / p.right.z;
    let (lw, rh) = (p.left.length(), p.right.length());
    let center = 1.0 - a;
    let half = width_units / 2.0 / lw;
    let bottom = 1.0 - b + below_units / rh;
    let top = bottom - (above_units + below_units) / rh;
    let rect = [(center - half).max(0.0), top.max(0.0), (center + half).min(1.0), bottom.min(1.0)];
    (rect[0] < rect[2] && rect[1] < rect[3]).then(|| rect.map(|v| v as f32))
}

pub fn plane_color(p: &PlaneData) -> u32 {
    let n = p.normal;
    match p.kind {
        PlaneKind::Floor if n.z != 0.0 => 0xFFFFFF,
        PlaneKind::Floor if n.x != 0.0 => 0xBBBBBB,
        PlaneKind::Floor => 0xDDDDDD,
        _ if n.x == 0.0 && n.y == 0.0 => 0x999999,
        _ if n.y > 0.0 => 0xFFFFFF,
        _ if n.y == 0.0 => 0xCCCCCC,
        _ => 0x999999,
    }
}

pub fn visible(geometry: &RoomGeometry, p: &PlaneData) -> bool {
    let axis = geometry.direction_axis();
    let faces = |n: DVec3| n.length() > 0.0 && axis.dot(n) / (axis.length() * n.length()) <= -0.001;
    faces(p.normal) && p.secondary.iter().all(|&n| faces(n))
}

pub fn texture_size(p: &PlaneData, scale: f64) -> (i32, i32) {
    let pixels = |length: f64| (length * scale / 2.0).round() as i32;
    (pixels(p.left.length()), pixels(p.right.length()))
}

fn snapped(axis: DVec2, size: i32) -> DVec2 {
    let size = f64::from(size);
    let fit = |v: f64| if (v - size).abs() <= 1.0 { size } else { v };
    DVec2::new(fit(axis.x), fit(axis.y))
}

fn round(p: DVec2) -> DVec2 {
    DVec2::new(p.x.round(), p.y.round())
}

pub fn plane_shape(geometry: &RoomGeometry, index: usize, p: &PlaneData) -> Option<PlaneShape> {
    if !visible(geometry, p) {
        return None;
    }
    let corners = [p.loc, p.loc + p.right, p.loc + p.left + p.right, p.loc + p.left];
    let depths = corners.map(|c| geometry.depth(c));
    let [_, b, c, d] = corners.map(|w| round(geometry.screen_point(w)));
    let mut sort = depths.into_iter().fold(f64::MIN, f64::max) - geometry.depth(DVec3::ZERO);
    match p.kind {
        PlaneKind::Floor => sort -= (p.loc.z + 0f64.min(p.left.z).min(p.right.z)) * 8.0 - 1000.1,
        PlaneKind::Wall => sort += 1000.5,
        PlaneKind::Landscape => sort += 1000.52,
    }
    let thin = p.left.length() < 1.0 || p.right.length() < 1.0;
    if thin && p.kind != PlaneKind::Floor {
        sort += 500.0;
    }
    let (mut u, mut v) = (b - c, d - c);
    if p.kind != PlaneKind::Floor {
        let (width, height) = texture_size(p, geometry.scale());
        (u, v) = (snapped(u, width), snapped(v, height));
    }
    Some(PlaneShape {
        index,
        kind: p.kind,
        origin: [c.x as f32, c.y as f32],
        axis_u: [u.x as f32, u.y as f32],
        axis_v: [v.x as f32, v.y as f32],
        width: u.length() as f32,
        height: v.length() as f32,
        sort,
        color: plane_color(p),
        normal: p.normal,
        left_len: p.left.length(),
        right_len: p.right.length(),
        floor_offset: [(p.loc.x + p.left.x + 0.5).rem_euclid(1.0), (p.loc.y + p.right.y + 0.5).rem_euclid(1.0)],
    })
}

pub fn plane_shapes(geometry: &RoomGeometry, planes: &[PlaneData]) -> Vec<PlaneShape> {
    let mut shapes: Vec<PlaneShape> = planes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != PlaneKind::Landscape)
        .filter_map(|(i, p)| plane_shape(geometry, i, p))
        .collect();
    shapes.sort_by(|a, b| b.sort.total_cmp(&a.sort));
    shapes
}

/// The floor of one tile, over the plane it is a part of and under whatever stands on it.
pub fn tile_shape(geometry: &RoomGeometry, (x, y): (i32, i32), height: f64) -> Option<PlaneShape> {
    let tile = PlaneData {
        kind: PlaneKind::Floor,
        loc: DVec3::new(f64::from(x) + 0.5, f64::from(y) + 0.5, height),
        left: DVec3::NEG_X,
        right: DVec3::NEG_Y,
        normal: DVec3::Z,
        secondary: Vec::new(),
    };
    let shape = plane_shape(geometry, 0, &tile)?;
    Some(PlaneShape { sort: shape.sort - OVER_ITS_PLANE, ..shape })
}

pub fn object_depth(geometry: &RoomGeometry, loc: DVec3, accurate_z: bool) -> Option<(f64, f64, f64)> {
    let mut s = geometry.screen(loc)?;
    if !accurate_z && (loc.x.round() != loc.x || loc.y.round() != loc.y) {
        s.depth = geometry.screen(DVec3::new(loc.x.round(), loc.y.round(), loc.z))?.depth;
    }
    Some((s.x.round(), s.y.round(), s.depth + s.x.round().abs() * 12e-8))
}

pub fn tile_at(geometry: &RoomGeometry, planes: &[PlaneData], screen: DVec2) -> Option<(i32, i32, f64)> {
    let mut best: Option<(f64, i32, i32, f64)> = None;
    for p in planes.iter().filter(|p| p.kind == PlaneKind::Floor && p.normal.z > 0.0) {
        let Some(uv) = geometry.plane_position(screen, p.loc, p.left, p.right) else {
            continue;
        };
        if uv.x < 0.0 || uv.y < 0.0 || uv.x >= p.left.length() || uv.y >= p.right.length() {
            continue;
        }
        let hit = p.loc + p.left * (uv.x / p.left.length()) + p.right * (uv.y / p.right.length());
        let depth = geometry.depth(hit);
        if best.is_none_or(|b| depth < b.0) {
            best = Some((depth, (hit.x + 0.499).trunc() as i32, (hit.y + 0.499).trunc() as i32, hit.z));
        }
    }
    best.map(|(_, x, y, z)| (x, y, z))
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WallItemSize {
    pub width: f64,
    pub height: f64,
    pub center: f64,
}

fn fitted(at: f64, low: f64, high: f64) -> Option<f64> {
    let at = if at < low && at <= high {
        low
    } else if at >= low && at > high {
        high
    } else {
        at
    };
    (at >= low && at <= high).then_some(at)
}

impl WallItemSize {
    fn place(self, wall: &PlaneData, at: DVec2) -> Option<DVec3> {
        let (width, height) = (wall.left.length(), wall.right.length());
        let x = fitted(at.x, self.width / 2.0, width - self.width / 2.0)?;
        let y = fitted(at.y, self.center, height - (self.height - self.center))?;
        Some(wall.loc + wall.left * (x / width) + wall.right * (y / height))
    }
}

struct WallHit<'a> {
    point: DVec3,
    direction: i32,
    wall: &'a PlaneData,
    at: DVec2,
}

pub fn wall_at(geometry: &RoomGeometry, planes: &[PlaneData], screen: DVec2) -> Option<(DVec3, i32)> {
    wall_under(geometry, planes, screen).map(|hit| (hit.point, hit.direction))
}

pub fn wall_item_at(geometry: &RoomGeometry, planes: &[PlaneData], screen: DVec2, size: WallItemSize) -> Option<(DVec3, i32)> {
    let hit = wall_under(geometry, planes, screen)?;
    Some((size.place(hit.wall, hit.at)?, hit.direction))
}

fn wall_under<'a>(geometry: &RoomGeometry, planes: &'a [PlaneData], screen: DVec2) -> Option<WallHit<'a>> {
    let mut best: Option<(f64, WallHit)> = None;
    for p in planes.iter().filter(|p| p.kind == PlaneKind::Wall) {
        let Some(uv) = geometry.plane_position(screen, p.loc, p.left, p.right) else { continue };
        if uv.x < 0.0 || uv.y < 0.0 || uv.x >= p.left.length() || uv.y >= p.right.length() {
            continue;
        }
        let hit = p.loc + p.left * (uv.x / p.left.length()) + p.right * (uv.y / p.right.length());
        let direction = if p.normal.x.abs() > p.normal.y.abs() { LEFT_WALL } else { RIGHT_WALL };
        let depth = geometry.depth(hit);
        if best.as_ref().is_none_or(|b| depth < b.0) {
            best = Some((depth, WallHit { point: hit, direction, wall: p, at: uv }));
        }
    }
    best.map(|(_, hit)| hit)
}

const LEFT_WALL: i32 = 90;
const RIGHT_WALL: i32 = 180;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heightmap::FloorMap;

    #[test]
    fn picks_tiles_through_the_floor() {
        let m = FloorMap::parse("xxxxx\rx000x\r0000x\rx100x\rxxxxx\r", false, -1);
        let planes = m.planes(1.0, 1.0);
        let mut g = RoomGeometry::new(64.0);
        g.set_location(DVec3::new(2.0, 2.0, 0.0));
        for (x, y, z) in [(1, 1, 0.0), (2, 2, 0.0), (3, 1, 0.0), (1, 3, 1.0), (3, 3, 0.0)] {
            let s = g.screen_point(DVec3::new(x as f64, y as f64, z));
            assert_eq!(tile_at(&g, &planes.planes, s).map(|t| (t.0, t.1)), Some((x, y)));
        }
        assert!(tile_at(&g, &planes.planes, DVec2::new(5000.0, 0.0)).is_none());
        let shapes = plane_shapes(&g, &planes.planes);
        assert!(shapes.iter().any(|s| s.kind == PlaneKind::Wall));
        assert!(shapes.windows(2).all(|w| w[0].sort >= w[1].sort));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallSpot {
    pub wall_x: i32,
    pub wall_y: i32,
    pub local_x: i32,
    pub local_y: i32,
    pub right: bool,
}

fn js_int(text: &str) -> Option<i32> {
    let t = text.trim_start();
    let digits_from = usize::from(t.starts_with(['-', '+']));
    let end = t[digits_from..].find(|c: char| !c.is_ascii_digit()).map_or(t.len(), |i| i + digits_from);
    (end > digits_from).then(|| t[..end].parse().ok()).flatten()
}

fn js_float(text: &str) -> Option<f64> {
    let t = text.trim_start();
    (1..=t.len()).rev().filter(|&n| t.is_char_boundary(n)).find_map(|n| t[..n].parse::<f64>().ok().filter(|v| v.is_finite()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallLocation {
    Spot(WallSpot),
    Old { y: f64, z: f64, right: bool },
}

impl WallLocation {
    pub fn parse(location: &str) -> Option<Self> {
        let parts: Vec<&str> = location.split(' ').collect();
        if location.starts_with(':') {
            let [wall, local, direction, ..] = parts.as_slice() else { return None };
            let (wall, local) = (wall.get(3..)?, local.get(2..)?);
            let (wall, local): (Vec<&str>, Vec<&str>) = (wall.split(',').collect(), local.split(',').collect());
            let ([wall_x, wall_y, ..], [local_x, local_y, ..]) = (wall.as_slice(), local.as_slice()) else { return None };
            let spot = WallSpot {
                wall_x: js_int(wall_x)?,
                wall_y: js_int(wall_y)?,
                local_x: js_int(local_x)?,
                local_y: js_int(local_y)?,
                right: *direction == "r",
            };
            return Some(Self::Spot(spot));
        }
        let [side, position, ..] = parts.as_slice() else { return None };
        let values: Vec<&str> = position.split(',').collect();
        let [y, z, _, ..] = values.as_slice() else { return None };
        Some(Self::Old { y: js_float(y)?, z: js_float(z)?, right: matches!(*side, "rightwall" | "frontwall") })
    }

    pub fn direction(&self) -> i32 {
        match self {
            Self::Spot(spot) => spot.direction(),
            Self::Old { right: true, .. } => RIGHT_WALL,
            Self::Old { right: false, .. } => LEFT_WALL,
        }
    }

    pub fn location(&self, walls: &LegacyWalls<impl Fn(i32, i32) -> f64>) -> DVec3 {
        match *self {
            Self::Spot(spot) => spot.location(walls.scale, &walls.tile_height),
            Self::Old { y, z, right } => walls.old_location(y, z, right),
        }
    }
}

pub struct LegacyWalls<F> {
    pub scale: f64,
    pub floor_height: f64,
    pub width: i32,
    pub height: i32,
    pub tile_height: F,
}

fn legacy_location(scale: f64, wall: (f64, f64), local: (f64, f64), right: bool, height: f64) -> DVec3 {
    let half = scale / 2.0;
    let ((mut x, mut y), (lx, ly), mut z) = (wall, local, height);
    if right {
        x += lx / half - 0.5;
        y += 0.5;
        z -= (ly - lx / 2.0) / half;
    } else {
        y += (half - lx) / half - 0.5;
        x += 0.5;
        z -= (ly - (half - lx) / 2.0) / half;
    }
    DVec3::new(x, y, z)
}

impl<F: Fn(i32, i32) -> f64> LegacyWalls<F> {
    pub fn old_location(&self, y: f64, z: f64, right: bool) -> DVec3 {
        let first = y.ceil() as i32;
        let fraction = first as f64 - y;
        let (mut wall_x, mut wall_y, mut depth, mut right) = (0, 0, 0.0, right);
        for (row, column) in (first..).zip(0..self.width) {
            if row >= 0 && row < self.height {
                if (self.tile_height)(column, row) <= self.floor_height {
                    (wall_x, wall_y, depth, right) = (column - 1, row, column as f64, false);
                    break;
                }
                if (self.tile_height)(column, row + 1) <= self.floor_height {
                    (wall_x, wall_y, depth, right) = (column, row, row as f64 - y, true);
                    break;
                }
            }
        }
        let local_x = self.scale / 2.0 * fraction;
        let lift = -depth * self.scale / 2.0 + -z * 18.0 / 32.0 * self.scale / 2.0;
        let mut local_y = (self.tile_height)(wall_x, wall_y) * self.scale / 2.0 + lift;
        local_y += if right { fraction * self.scale / 4.0 } else { (1.0 - fraction) * self.scale / 4.0 };
        legacy_location(self.scale, (wall_x as f64, wall_y as f64), (local_x, local_y), right, (self.tile_height)(wall_x, wall_y))
    }
}

impl WallSpot {
    pub fn parse(location: &str) -> Option<Self> {
        match WallLocation::parse(location)? {
            WallLocation::Spot(spot) => Some(spot),
            WallLocation::Old { .. } => None,
        }
    }

    pub fn direction(&self) -> i32 {
        if self.right { RIGHT_WALL } else { LEFT_WALL }
    }

    pub fn from_point(point: DVec3, direction: i32, scale: f64, tile_height: impl Fn(i32, i32) -> f64) -> Option<Self> {
        let half = scale / 2.0;
        let (wall_x, wall_y, local_x, right) = match direction {
            LEFT_WALL => {
                let (x, y) = ((point.x - 0.5).floor() as i32, (point.y + 0.5).floor() as i32);
                (x, y, half - (point.y - y as f64 + 0.5) * half, false)
            }
            RIGHT_WALL => {
                let (x, y) = ((point.x + 0.5).floor() as i32, (point.y - 0.5).floor() as i32);
                (x, y, (point.x + 0.5 - x as f64) * half, true)
            }
            _ => return None,
        };
        let height = tile_height(wall_x, wall_y);
        let lift = if right { local_x / 2.0 } else { (half - local_x) / 2.0 };
        let local_y = (height - point.z) * half + lift;
        Some(Self { wall_x, wall_y, local_x: local_x.trunc() as i32, local_y: local_y.trunc() as i32, right })
    }

    pub fn to_location_string(&self) -> String {
        format!(":w={},{} l={},{} {}", self.wall_x, self.wall_y, self.local_x, self.local_y, if self.right { "r" } else { "l" })
    }

    pub fn location(&self, scale: f64, tile_height: impl Fn(i32, i32) -> f64) -> DVec3 {
        let height = tile_height(self.wall_x, self.wall_y);
        let (wall, local) = ((self.wall_x as f64, self.wall_y as f64), (self.local_x as f64, self.local_y as f64));
        legacy_location(scale, wall, local, self.right, height)
    }
}

#[cfg(test)]
mod wall_tests {
    use super::*;

    #[test]
    fn wall_items_stay_whole_on_their_wall() {
        let (left, right) = (DVec3::new(0.0, -4.0, 0.0), DVec3::new(0.0, 0.0, 3.6));
        let wall = PlaneData {
            kind: PlaneKind::Wall,
            loc: DVec3::new(0.5, 4.5, 0.0),
            left,
            right,
            normal: left.cross(right),
            secondary: Vec::new(),
        };
        let size = WallItemSize { width: 2.0, height: 1.6, center: 0.8 };
        let placed = |x, y| size.place(&wall, DVec2::new(x, y)).map(|p| (p.y, (p.z * 1e6).round() / 1e6));
        assert_eq!(placed(2.0, 1.5), Some((2.5, 1.5)));
        assert_eq!(placed(0.1, 0.2), Some((3.5, 0.8)));
        assert_eq!(placed(3.9, 3.5), Some((1.5, 2.8)));
        let wide = WallItemSize { width: 5.0, ..size };
        assert_eq!(wide.place(&wall, DVec2::new(2.0, 1.5)), None);
    }

    #[test]
    fn parses_and_places_wall_spots() {
        let s = WallSpot::parse(":w=3,1 l=12,40 r").unwrap();
        assert_eq!((s.wall_x, s.wall_y, s.local_x, s.local_y, s.right), (3, 1, 12, 40, true));
        assert_eq!(s.direction(), 180);
        let at = s.location(64.0, |_, _| 3.6);
        assert!((at.x - (3.0 + 12.0 / 32.0 - 0.5)).abs() < 1e-9 && (at.y - 1.5).abs() < 1e-9);
        assert!((at.z - (3.6 - (40.0 - 6.0) / 32.0)).abs() < 1e-9);
        assert!(WallSpot::parse("frontwall 1.2").is_none());
        let lenient = WallLocation::parse(":w=3,1 l=12.5,40px r").unwrap();
        assert_eq!(lenient, WallLocation::Spot(WallSpot { wall_x: 3, wall_y: 1, local_x: 12, local_y: 40, right: true }));
        assert_eq!(WallLocation::parse(":w=3,1 l=x,40 r"), None);
        for text in [":w=3,1 l=12,40 r", ":w=0,4 l=20,30 l"] {
            let spot = WallSpot::parse(text).unwrap();
            let point = spot.location(64.0, |_, _| 3.6);
            let back = WallSpot::from_point(point, spot.direction(), 64.0, |_, _| 3.6).unwrap();
            assert_eq!(back.to_location_string(), text);
        }
    }
}

#[cfg(test)]
mod legacy_tests {
    use super::*;

    fn walls(scale: f64) -> LegacyWalls<impl Fn(i32, i32) -> f64> {
        let map = ["xxxx", "x000", "x000", "x000"];
        LegacyWalls {
            scale,
            floor_height: 0.0,
            width: 4,
            height: 4,
            tile_height: move |x: i32, y: i32| match map.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)) {
                Some(b'0') => 0.0,
                Some(_) => 3.6,
                None => 0.0,
            },
        }
    }

    #[test]
    fn small_rooms_read_offsets_at_their_own_scale() {
        let spot = WallSpot { wall_x: 2, wall_y: 0, local_x: 8, local_y: 20, right: true };
        let small = WallLocation::Spot(spot).location(&walls(32.0));
        assert!((small.x - (2.0 + 8.0 / 16.0 - 0.5)).abs() < 1e-9);
        assert!((small.z - (3.6 - (20.0 - 4.0) / 16.0)).abs() < 1e-9);
        let large = WallLocation::Spot(spot).location(&walls(64.0));
        assert!((large.x - small.x).abs() > 0.2);
    }

    #[test]
    fn old_format_locations_find_their_wall_like_the_reference() {
        let old = WallLocation::parse("leftwall 2.5,1.0,0").unwrap();
        assert_eq!(old, WallLocation::Old { y: 2.5, z: 1.0, right: false });
        assert_eq!(old.direction(), LEFT_WALL);
        let near = |a: DVec3, b: DVec3| (a - b).length() < 1e-9;
        assert!(near(old.location(&walls(64.0)), DVec3::new(0.0, 3.5, 1.0625)));
        let left = WallLocation::parse("leftwall 0.5,1.0,0").unwrap();
        assert!(near(left.location(&walls(64.0)), DVec3::new(0.5, 2.0, 1.5625)));
        assert_eq!(WallLocation::parse("rightwall 1.5,2").map(|_| ()), None);
    }
}
