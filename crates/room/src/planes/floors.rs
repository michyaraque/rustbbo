use glam::DVec3;

use super::{Cells, FLOOR_THICKNESS, PlaneData, PlaneKind, Point, RoomPlanes, TILE_BLOCKED};

impl RoomPlanes {
    pub(super) fn add_floor(&mut self, loc: DVec3, left: DVec3, right: DVec3, edges: [bool; 4]) {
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

    pub(super) fn add_plane(&mut self, kind: PlaneKind, loc: DVec3, left: DVec3, right: DVec3, secondary: Vec<DVec3>) -> bool {
        if left.length() == 0.0 || right.length() == 0.0 {
            return false;
        }
        let secondary = secondary.into_iter().filter(|n| n.length() > 0.0).map(DVec3::normalize).collect();
        self.planes.push(PlaneData { kind, loc, left, right, normal: left.cross(right), secondary });
        true
    }

    pub(super) fn extract_planes(&mut self, e: &[Vec<i32>], cells: Cells) {
        let d = e.len();
        let c = e.first().map_or(0, Vec::len);
        let (last_row, last_column) = (cells.rows.end.min(d), cells.columns.end.min(c));
        let at = |y: usize, x: usize| e.get(y).and_then(|r| r.get(x)).copied();
        let mut used = vec![vec![false; c]; d];
        for row in cells.rows.start..last_row {
            for u in cells.columns.start..last_column {
                let p = e[row][u];
                if p < 0 || used[row][u] {
                    continue;
                }
                let w = u == 0 || e[row][u - 1] != p;
                let i = row == 0 || e[row - 1][u] != p;
                let mut m = u + 1;
                while m < last_column && !(e[row][m] != p || used[row][m] || (row > 0 && (e[row - 1][m] == p) == i)) {
                    m += 1;
                }
                let mut cflag = m == c || e[row][m] != p;
                let mut edge = false;
                let mut stop = false;
                let mut v = row + 1;
                while v <= last_row && !stop {
                    edge = v == d || at(v, u) != Some(p);
                    stop = v == last_row || edge || (u > 0 && (at(v, u - 1) == Some(p)) == w) || (m < c && (at(v, m) == Some(p)) == cflag);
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

pub(super) fn find_entrance(rows: &[Vec<i32>]) -> Option<Point> {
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

pub(super) fn pad(rows: &mut Vec<Vec<i32>>) {
    for r in rows.iter_mut() {
        r.insert(0, TILE_BLOCKED);
        r.push(TILE_BLOCKED);
    }
    let w = rows.first().map_or(2, Vec::len);
    rows.insert(0, vec![TILE_BLOCKED; w]);
    rows.push(vec![TILE_BLOCKED; w]);
}

pub(super) fn unpad(rows: &mut Vec<Vec<i32>>) {
    rows.remove(0);
    rows.pop();
    for r in rows.iter_mut() {
        r.remove(0);
        r.pop();
    }
}

pub(super) fn add_tile_types(e: &mut [Vec<i32>]) {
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

pub(super) fn expand(e: &[Vec<i32>]) -> Vec<Vec<i32>> {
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
