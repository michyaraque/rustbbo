use glam::DVec3;

pub const TILE_BLOCKED: i32 = -110;
pub const TILE_HOLE: i32 = -100;
const FLOOR_THICKNESS: f64 = 0.25;
const WALL_THICKNESS: f64 = 0.25;
const MAX_WALL_ADDITIONAL_HEIGHT: f64 = 20.0;

const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const NORMALS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

fn v2(p: (i32, i32)) -> DVec3 {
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
struct Point {
    x: i32,
    y: i32,
}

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

pub struct RoomPlanes {
    width: i32,
    height: i32,
    tiles: Vec<i32>,
    min: Point,
    max: Point,
    wall_height_value: f64,
    fixed_wall_height: i32,
    floor_height: f64,
    wall_top: f64,
    pub wall_thickness: f64,
    pub floor_thickness: f64,
    pub planes: Vec<PlaneData>,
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

    pub fn wall_height(&self) -> f64 {
        if self.fixed_wall_height != -1 { self.fixed_wall_height as f64 + 3.6 } else { self.wall_height_value }
    }

    fn raw(&self, x: i32, y: i32) -> i32 {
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

    fn rows(&self) -> Vec<Vec<i32>> {
        self.tiles.chunks(self.width.max(1) as usize).map(<[i32]>::to_vec).collect()
    }

    pub fn build(&mut self, fixed_wall_height: i32) {
        self.fixed_wall_height = fixed_wall_height;
        self.planes.clear();
        let entrance = find_entrance(&self.rows());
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
        self.extract_planes(&expanded);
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

    fn create_walls(&mut self) {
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

    fn add_floor(&mut self, loc: DVec3, left: DVec3, right: DVec3, edges: [bool; 4]) {
        if !self.add_plane(PlaneKind::Floor, loc, left, right, Vec::new()) {
            return;
        }
        let [c, w, e, i] = edges;
        let b = DVec3::new(0.0, 0.0, FLOOR_THICKNESS * self.floor_thickness);
        let base = loc - b;
        if e {
            self.add_plane(PlaneKind::Floor, base, left, b, Vec::new());
        }
        if i {
            self.add_plane(PlaneKind::Floor, base + left + right, -left, b, Vec::new());
        }
        if c {
            self.add_plane(PlaneKind::Floor, base + right, -right, b, Vec::new());
        }
        if w {
            self.add_plane(PlaneKind::Floor, base + left, right, b, Vec::new());
        }
    }

    fn add_plane(&mut self, kind: PlaneKind, loc: DVec3, left: DVec3, right: DVec3, secondary: Vec<DVec3>) -> bool {
        if left.length() == 0.0 || right.length() == 0.0 {
            return false;
        }
        self.planes.push(PlaneData { kind, loc, left, right, normal: left.cross(right), secondary });
        true
    }

    fn extract_planes(&mut self, e: &[Vec<i32>]) {
        let d = e.len();
        let c = e.first().map_or(0, Vec::len);
        let at = |y: usize, x: usize| e.get(y).and_then(|r| r.get(x)).copied();
        let mut used = vec![vec![false; c]; d];
        for row in 0..d {
            for u in 0..c {
                let p = e[row][u];
                if p < 0 || used[row][u] {
                    continue;
                }
                let w = u == 0 || e[row][u - 1] != p;
                let i = row == 0 || e[row - 1][u] != p;
                let mut m = u + 1;
                while m < c && !(e[row][m] != p || used[row][m] || (row > 0 && (e[row - 1][m] == p) == i)) {
                    m += 1;
                }
                let mut cflag = m == c || e[row][m] != p;
                let mut edge = false;
                let mut stop = false;
                let mut v = row + 1;
                while v <= d && !stop {
                    edge = v == d || at(v, u) != Some(p);
                    stop = v == d || edge || (u > 0 && (at(v, u - 1) == Some(p)) == w) || (m < c && (at(v, m) == Some(p)) == cflag);
                    if v == d {
                        break;
                    }
                    for y in u..m {
                        if (at(v, y) == Some(p)) == edge {
                            stop = true;
                            m = y;
                            break;
                        }
                    }
                    if stop {
                        break;
                    }
                    v += 1;
                }
                edge = edge || v == d;
                cflag = m == c || at(row, m) != Some(p);
                for yy in used.iter_mut().take(v).skip(row) {
                    for cell in yy.iter_mut().take(m).skip(u) {
                        *cell = true;
                    }
                }
                let k = u as f64 / 4.0 - 0.5;
                let s = row as f64 / 4.0 - 0.5;
                let g = (m - u) as f64 / 4.0;
                let z = (v - row) as f64 / 4.0;
                self.add_floor(
                    DVec3::new(k + g, s + z, p as f64 / 4.0),
                    DVec3::new(-g, 0.0, 0.0),
                    DVec3::new(0.0, -z, 0.0),
                    [cflag, w, edge, i],
                );
            }
        }
    }
}

fn find_entrance(rows: &[Vec<i32>]) -> Option<Point> {
    if rows.is_empty() {
        return None;
    }
    let mut firsts = Vec::with_capacity(rows.len());
    for row in rows {
        if row.is_empty() {
            return None;
        }
        firsts.push(row.iter().position(|&h| h >= 0).map_or(row.len() as i32 + 1, |x| x as i32));
    }
    (1..firsts.len().saturating_sub(1)).find_map(|r| {
        let (a, s, o) = (firsts[r], firsts[r - 1], firsts[r + 1]);
        (a < s && a < o).then_some(Point { x: a, y: r as i32 })
    })
}

fn pad(rows: &mut Vec<Vec<i32>>) {
    for r in rows.iter_mut() {
        r.insert(0, TILE_BLOCKED);
        r.push(TILE_BLOCKED);
    }
    let w = rows.first().map_or(2, Vec::len);
    rows.insert(0, vec![TILE_BLOCKED; w]);
    rows.push(vec![TILE_BLOCKED; w]);
}

fn unpad(rows: &mut Vec<Vec<i32>>) {
    rows.remove(0);
    rows.pop();
    for r in rows.iter_mut() {
        r.remove(0);
        r.pop();
    }
}

fn add_tile_types(e: &mut [Vec<i32>]) {
    let t = e.len().saturating_sub(1);
    let r = e.first().map_or(1, Vec::len).saturating_sub(1);
    for a in 1..t {
        for s in 1..r {
            let o = e[a][s];
            if o < 0 {
                continue;
            }
            let g = |y: usize, x: usize| e[y][x] & 255;
            let (d, c, f) = (g(a - 1, s - 1), g(a - 1, s), g(a - 1, s + 1));
            let (l, b) = (g(a, s - 1), g(a, s + 1));
            let (lo, u, p) = (g(a + 1, s - 1), g(a + 1, s), g(a + 1, s + 1));
            let m = o + 1;
            let mut v = if d == m || c == m || l == m { 8 } else { 0 }
                | if f == m || c == m || b == m { 4 } else { 0 }
                | if lo == m || u == m || l == m { 2 } else { 0 }
                | if p == m || u == m || b == m { 1 } else { 0 };
            if v == 15 {
                v = 0;
            }
            e[a][s] = o | (v << 8);
        }
    }
}

fn expand(e: &[Vec<i32>]) -> Vec<Vec<i32>> {
    let t = e.len();
    let r = e.first().map_or(0, Vec::len);
    let mut a = vec![vec![0i32; r * 4]; t * 4];
    for (o, row) in e.iter().enumerate().take(t) {
        for (c, &f) in row.iter().enumerate().take(r) {
            let (s, d) = (o * 4, c * 4);
            if f <= 255 {
                for row in a.iter_mut().skip(s).take(4) {
                    for cell in row.iter_mut().skip(d).take(4) {
                        *cell = if f < 0 { f } else { f * 4 };
                    }
                }
                continue;
            }
            let l = (f & 255) * 4;
            let b = l + ((f >> 11) & 1) * 3;
            let g = l + ((f >> 10) & 1) * 3;
            let u = l + ((f >> 9) & 1) * 3;
            let p = l + ((f >> 8) & 1) * 3;
            for m in 0..3usize {
                let v = m + 1;
                let (mi, vi) = (m as i32, v as i32);
                a[s][d + m] = (b * (3 - mi) + g * mi) / 3;
                a[s + 3][d + v] = (u * (3 - vi) + p * vi) / 3;
                a[s + v][d] = (b * (3 - vi) + u * vi) / 3;
                a[s + m][d + 3] = (g * (3 - mi) + p * mi) / 3;
            }
            a[s + 1][d + 1] = if b > l { l + 2 } else { l + 1 };
            a[s + 1][d + 2] = if g > l { l + 2 } else { l + 1 };
            a[s + 2][d + 1] = if u > l { l + 2 } else { l + 1 };
            a[s + 2][d + 2] = if p > l { l + 2 } else { l + 1 };
        }
    }
    a
}
