use glam::DVec3;

use super::{
    DIRECTIONS, FLOOR_THICKNESS, MAX_WALL_ADDITIONAL_HEIGHT, NORMALS, PlaneKind, Point, RoomPlanes, TILE_BLOCKED, TILE_HOLE,
    WALL_THICKNESS, v2,
};

#[derive(Default)]
struct WallData {
    corners: Vec<Point>,
    directions: Vec<usize>,
    lengths: Vec<i32>,
    borders: Vec<bool>,
    left_turns: Vec<bool>,
    hidden: Vec<bool>,
    left_cut: Vec<bool>,
    right_cut: Vec<bool>,
}

impl WallData {
    fn count(&self) -> usize {
        self.corners.len()
    }

    fn add(&mut self, corner: Point, direction: usize, length: i32, border: bool, left_turn: bool) {
        let duplicate = (0..self.count()).any(|i| {
            self.corners[i] == corner
                && self.directions[i] == direction
                && self.lengths[i] == length
                && self.borders[i] == border
                && self.left_turns[i] == left_turn
        });
        if duplicate {
            return;
        }
        self.corners.push(corner);
        self.directions.push(direction);
        self.lengths.push(length);
        self.borders.push(border);
        self.left_turns.push(left_turn);
        self.hidden.push(false);
        self.left_cut.push(false);
        self.right_cut.push(false);
    }

    fn end(&self, i: usize) -> Point {
        let d = DIRECTIONS[self.directions[i]];
        Point { x: self.corners[i].x + d.0 * self.lengths[i], y: self.corners[i].y + d.1 * self.lengths[i] }
    }

    fn set_length(&mut self, i: usize, length: i32) {
        if length < self.lengths[i] {
            self.lengths[i] = length;
            self.right_cut[i] = true;
        }
    }

    fn move_corner(&mut self, i: usize, by: i32) {
        if by > 0 && by < self.lengths[i] {
            let d = DIRECTIONS[self.directions[i]];
            self.corners[i] = Point { x: self.corners[i].x + by * d.0, y: self.corners[i].y + by * d.1 };
            self.lengths[i] -= by;
            self.left_cut[i] = true;
        }
    }
}

impl RoomPlanes {
    fn generate_walls(&self, start: Point, holes_are_walls: bool) -> Option<WallData> {
        let mut data = WallData::default();
        let mut side = 0usize;
        let mut at = start;
        for _ in 0..1000 {
            let previous = side;
            let border = at.x < self.min.x || at.x > self.max.x || at.y < self.min.y || at.y > self.max.y;
            let next = self.extract(side, at, holes_are_walls)?;
            let mut length = (next.x - at.x).abs() + (next.y - at.y).abs();
            let left_turn = at.x == next.x || at.y == next.y;
            if left_turn {
                side = (side + 3) % 4;
                length += 1;
            } else {
                side = (side + 1) % 4;
                length -= 1;
            }
            data.add(at, previous, length, border, left_turn);
            if next == start && next != at {
                break;
            }
            at = next;
        }
        (data.count() > 0).then_some(data)
    }

    fn extract(&self, side: usize, e: Point, holes_are_walls: bool) -> Option<Point> {
        let limit = if holes_are_walls { TILE_HOLE } else { TILE_BLOCKED };
        for r in 1..1000 {
            let (ahead, beside, hit_beside) = match side {
                0 => ((e.x + r, e.y), (e.x + r, e.y + 1), Point { x: e.x + r, y: e.y + 1 }),
                1 => ((e.x, e.y + r), (e.x - 1, e.y + r), Point { x: e.x - 1, y: e.y + r }),
                2 => ((e.x - r, e.y), (e.x - r, e.y - 1), Point { x: e.x - r, y: e.y - 1 }),
                _ => ((e.x, e.y - r), (e.x + 1, e.y - r), Point { x: e.x + 1, y: e.y - r }),
            };
            if self.raw(ahead.0, ahead.1) > limit {
                return Some(match side {
                    0 => Point { x: e.x + r - 1, y: e.y },
                    1 => Point { x: e.x, y: e.y + r - 1 },
                    2 => Point { x: e.x - (r - 1), y: e.y },
                    _ => Point { x: e.x, y: e.y - (r - 1) },
                });
            }
            if self.raw(beside.0, beside.1) <= limit {
                return Some(hit_beside);
            }
        }
        None
    }

    fn hide_peninsulas(data: &mut WallData) {
        let mut t = 0;
        while t < data.count() {
            let (start, mut end) = (t, t);
            let mut turns = 0;
            let mut peninsula = false;
            while t < data.count() && !data.borders[t] {
                if data.left_turns[t] {
                    turns += 1;
                } else if turns > 0 {
                    turns -= 1;
                }
                if turns > 1 {
                    peninsula = true;
                }
                end = t;
                t += 1;
            }
            if peninsula {
                for i in start..=end {
                    data.hidden[i] = true;
                }
            }
            t += 1;
        }
    }

    fn update_walls_next_to_holes(&self, data: &mut WallData) {
        for t in 0..data.count() {
            if data.hidden[t] {
                continue;
            }
            let (corner, d, n, length) = (data.corners[t], DIRECTIONS[data.directions[t]], NORMALS[data.directions[t]], data.lengths[t]);
            let mut holes = 0;
            for f in 0..length {
                if self.raw(corner.x + f * d.0 - n.0, corner.y + f * d.1 - n.1) == TILE_HOLE {
                    if f > 0 && holes == 0 {
                        data.set_length(t, f);
                        break;
                    }
                    holes += 1;
                } else if holes > 0 {
                    data.move_corner(t, holes);
                    break;
                }
            }
            if holes == length {
                data.hidden[t] = true;
            }
        }
    }

    fn original_index(a: Point, b: Point, original: &WallData) -> Option<usize> {
        let (min_y, max_y, min_x, max_x) = (a.y.min(b.y), a.y.max(b.y), a.x.min(b.x), a.x.max(b.x));
        (0..original.count()).find(|&c| {
            let (f, l) = (original.corners[c], original.end(c));
            if a.x == b.x {
                f.x == a.x && l.x == a.x && f.y.min(l.y) <= min_y && max_y <= f.y.max(l.y)
            } else {
                a.y == b.y && f.y == a.y && l.y == a.y && f.x.min(l.x) <= min_x && max_x <= f.x.max(l.x)
            }
        })
    }

    fn hide_originally_hidden(data: &mut WallData, original: &WallData) {
        for r in 0..data.count() {
            if data.hidden[r] {
                continue;
            }
            match Self::original_index(data.corners[r], data.end(r), original) {
                Some(c) if !original.hidden[c] => {}
                _ => data.hidden[r] = true,
            }
        }
    }

    pub(super) fn create_walls(&mut self) {
        if self.tiles.is_empty() {
            return;
        }
        let fill = MAX_WALL_ADDITIONAL_HEIGHT.min(if self.fixed_wall_height != -1 {
            self.fixed_wall_height as f64
        } else {
            self.tiles.iter().copied().max().unwrap_or(0) as f64
        });
        let x = self.min.x;
        let mut y = self.min.y;
        let mut found = false;
        while y <= self.max.y {
            if self.raw(x, y) > TILE_HOLE {
                y -= 1;
                found = true;
                break;
            }
            y += 1;
        }
        if !found {
            return;
        }
        let start = Point { x, y };
        if let (Some(mut with_holes), Some(mut original)) = (self.generate_walls(start, true), self.generate_walls(start, false)) {
            Self::hide_peninsulas(&mut original);
            self.update_walls_next_to_holes(&mut with_holes);
            Self::hide_originally_hidden(&mut with_holes, &original);
            self.add_walls(&with_holes, &original);
        }
        self.wall_top = fill + self.wall_height();
        let filled = -(self.wall_top.ceil() as i32);
        for i in 0..self.tiles.len() {
            if self.tiles[i] < 0 {
                let (x, y) = (i as i32 % self.width, i as i32 / self.width);
                self.set_tile(x, y, filled);
            }
        }
    }

    fn add_walls(&mut self, e: &WallData, t: &WallData) {
        let (r, a) = (e.count(), t.count());
        for s in 0..r {
            if e.hidden[s] {
                continue;
            }
            let (o, d, c) = (e.corners[s], e.directions[s], e.lengths[s]);
            let (f, l) = (DIRECTIONS[d], NORMALS[d]);
            let mut b = -1;
            for z in 0..c {
                let h = self.raw(o.x + z * f.0 + l.0, o.y + z * f.1 + l.1);
                if h >= 0 && (h < b || b < 0) {
                    b = h;
                }
            }
            let b = b as f64;
            let height = self.wall_height() + MAX_WALL_ADDITIONAL_HEIGHT.min(self.floor_height()) - b;
            let left = v2(f) * -(c as f64);
            let loc = DVec3::new(o.x as f64, o.y as f64, b) + v2(l) * 0.5 + v2(f) * -0.5 - left;
            let right = DVec3::new(0.0, 0.0, height);
            let original = Self::original_index(o, e.end(s), t);
            let next = original.map_or(e.directions[(s + 1) % r], |v| t.directions[(v + 1) % a]);
            let prev = original.map_or(e.directions[(s + r - 1) % r], |v| t.directions[(v + a - 1) % a]);
            let corner = if (next + 4 - d) % 4 == 3 {
                Some(v2(NORMALS[next]))
            } else if (d + 4 - prev) % 4 == 3 {
                Some(v2(NORMALS[prev]))
            } else {
                None
            };
            let left_cut = !e.left_turns[(s + r - 1) % r] || e.left_cut[s];
            let right_cut = !e.left_turns[s] || e.right_cut[s];
            let next_visible = !e.hidden[(s + 1) % r];
            self.add_wall(loc, left, right, corner, left_cut, right_cut, next_visible);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_wall(
        &mut self,
        loc: DVec3,
        left: DVec3,
        right: DVec3,
        corner: Option<DVec3>,
        left_cut: bool,
        right_cut: bool,
        next_visible: bool,
    ) {
        let corner: Vec<DVec3> = corner.into_iter().collect();
        self.add_plane(PlaneKind::Wall, loc, left, right, corner.clone());
        self.add_plane(PlaneKind::Landscape, loc, left, right, corner.clone());
        let c = WALL_THICKNESS * self.wall_thickness;
        let f = FLOOR_THICKNESS * self.floor_thickness;
        let normal = left.cross(right);
        if normal.length() == 0.0 {
            return;
        }
        let b = normal * (1.0 / normal.length() * -c);
        let with = |extra: &[DVec3]| -> Vec<DVec3> {
            std::iter::once(normal).chain(extra.iter().copied()).chain(corner.iter().copied()).collect()
        };
        self.add_plane(PlaneKind::Wall, loc + right, left, b, with(&[]));
        let rl = right.length();
        if left_cut {
            self.add_plane(PlaneKind::Wall, loc + left + right, right * (-(rl + f) / rl), b, with(&[]));
        }
        if right_cut {
            self.add_plane(PlaneKind::Wall, loc + right * (-f / rl), right * ((rl + f) / rl), b, with(&[]));
            if next_visible {
                let step = left * (c / left.length());
                self.add_plane(PlaneKind::Wall, loc + right - step, step, b, with(&[left]));
            }
        }
    }
}
