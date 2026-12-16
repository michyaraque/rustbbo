use crate::imp1::{Imp1, Op};
use crate::num::fr;

const FAR_DISTANCE: f64 = -1e3;
const SCAN_Y_BIAS: f64 = 0.0010000000474974513;
const STEP: f64 = 1.0;
const INVERSE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub from: Point,
    pub to: Point,
}

pub fn flatten(imp1: &Imp1, matrix: &[f64; 6]) -> Vec<Line> {
    let [r, a, s, o, d, c] = *matrix;
    let transform = |x: f64, y: f64| Point { x: fr(x * r + y * a + s), y: fr(x * o + y * d + c) };
    let mut lines = Vec::new();
    let mut start: Option<Point> = None;
    let mut current = Point { x: 0.0, y: 0.0 };
    let mut push = |to: Point, start: &mut Option<Point>| {
        if let Some(from) = *start {
            lines.push(Line { from, to });
        }
        *start = Some(to);
    };
    for command in &imp1.commands {
        let u = transform(command.x, command.y);
        match command.op {
            Op::Move => start = Some(u),
            Op::Line => push(u, &mut start),
            Op::Quad => {
                let p = transform(command.cx, command.cy);
                let m = fr(p.x - (u.x + current.x) * 0.5);
                let v = fr(p.y - (u.y + current.y) * 0.5);
                let w = fr((m * m + v * v).sqrt());
                let steps = (w * 5.0).sqrt().trunc() as i64 + 1;
                let delta = fr(1.0 / steps as f64);
                let mut t = delta;
                for _ in 1..steps {
                    let k = fr(1.0 - t);
                    let s2 = fr(k * k);
                    let g = fr((t + t) * k);
                    let z = fr(t * t);
                    let point = Point { x: fr(current.x * s2 + p.x * g + u.x * z), y: fr(current.y * s2 + p.y * g + u.y * z) };
                    push(point, &mut start);
                    t = fr(t + delta);
                }
                push(u, &mut start);
            }
        }
        current = u;
    }
    lines
}

pub struct Distances {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
    distance: f64,
}

struct Edge {
    first: i64,
    rows: Vec<(f64, f64)>,
}

impl Edge {
    fn new(i: Vertex, e: Vertex, step_x: f64, step_d: f64, height: usize) -> Self {
        let (a, s) = if i.y <= e.y { (i, e) } else { (e, i) };
        let first = a.y.ceil().max(0.0) as i64;
        let last = (s.y.floor() as i64).min(height as i64 - 1);
        let c = fr(first as f64 - a.y);
        let mut x = fr(c * step_x + a.x);
        let mut distance = fr(c * step_d + a.distance);
        let mut rows = Vec::with_capacity((last - first + 1).max(0) as usize);
        for _ in first..=last {
            rows.push((x, distance));
            x = fr(x + step_x);
            distance = fr(distance + step_d);
        }
        Self { first, rows }
    }

    fn at(&self, row: i64) -> Option<(f64, f64)> {
        usize::try_from(row - self.first).ok().and_then(|i| self.rows.get(i).copied())
    }
}

impl Distances {
    fn set_if_nearer(&mut self, index: usize, value: f64) {
        if value.abs() <= (self.values[index] as f64).abs() {
            self.values[index] = value as f32;
        }
    }

    fn line_rectangle(&mut self, line: &Line, e: f64) {
        let (r, a) = (line.from, line.to);
        let s = fr(a.x - r.x);
        let o = fr(a.y - r.y);
        let d = fr((s * s + o * o).sqrt());
        if d.is_nan() || d <= 0.0 {
            return;
        }
        let c = fr(1.0 / d);
        let f = fr(o * c);
        let l = fr(-s * c);
        if f == 0.0 || l == 0.0 {
            self.axis_line(line, e, f);
            return;
        }
        let b = fr(e * f);
        let u = fr(e * l);
        let vertex = |x: f64, y: f64, distance: f64| Vertex { x: fr(x * INVERSE), y: fr(y * INVERSE), distance };
        let p = vertex(r.x - b, r.y - u, -e);
        let m = vertex(r.x + b, r.y + u, e);
        let v = vertex(a.x - b, a.y - u, -e);
        let w = vertex(a.x + b, a.y + u, e);
        let slope = fr(((a.x - r.x) * INVERSE) / ((a.y - r.y) * INVERSE));
        let cross = fr((f * INVERSE) / (l * INVERSE));
        let rate = fr(STEP / l);
        let h = self.height;
        let edges = [
            Edge::new(p, v, slope, 0.0, h),
            Edge::new(m, w, slope, 0.0, h),
            Edge::new(p, m, cross, rate, h),
            Edge::new(v, w, cross, rate, h),
        ];
        self.polygon_rows(&edges, fr(f * STEP));
    }

    fn polygon_rows(&mut self, edges: &[Edge; 4], e: f64) {
        let mut row_entries = Vec::with_capacity(4);
        for r in 0..self.height {
            row_entries.clear();
            row_entries.extend(edges.iter().filter_map(|edge| edge.at(r as i64)));
            if row_entries.len() < 2 {
                continue;
            }
            row_entries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let (s, o) = (row_entries[0], row_entries[row_entries.len() - 1]);
            let first = s.0.ceil().max(0.0);
            let last = (o.0.ceil() - 1.0).min(self.width as f64 - 1.0);
            if first > last {
                continue;
            }
            let mut f = fr((first - s.0) * e + s.1);
            let start = r * self.width;
            for x in first as usize..=last as usize {
                self.set_if_nearer(start + x, -f.abs());
                f = fr(f + e);
            }
        }
    }

    fn endpoint(&mut self, point: Point, e: f64) {
        let first_x = ((point.x - e) * INVERSE).ceil().max(0.0);
        let last_x = (((point.x + e) * INVERSE).ceil() - 1.0).min(self.width as f64 - 1.0);
        let first_y = ((point.y - e) * INVERSE).ceil().max(0.0);
        let last_y = (((point.y + e) * INVERSE).ceil() - 1.0).min(self.height as f64 - 1.0);
        if first_x > last_x || first_y > last_y {
            return;
        }
        let (first_x, last_x, first_y, last_y) = (first_x as usize, last_x as usize, first_y as usize, last_y as usize);
        let mut dx = Vec::with_capacity(last_x - first_x + 1);
        let mut c = fr(first_x as f64 * STEP - point.x);
        for _ in first_x..=last_x {
            dx.push(c);
            c = fr(c + STEP);
        }
        let mut f = fr(first_y as f64 * STEP - point.y);
        for y in first_y..=last_y {
            let row = y * self.width;
            for x in first_x..=last_x {
                let u = dx[x - first_x];
                let p = fr(u * u + f * f);
                let current = self.values[row + x] as f64;
                if current * current >= p {
                    self.values[row + x] = -(fr(p.sqrt()) as f32);
                }
            }
            f = fr(f + STEP);
        }
    }

    fn axis_line(&mut self, line: &Line, e: f64, normal_x: f64) {
        let (from, to) = (line.from, line.to);
        let vertical = normal_x != 0.0;
        let o = fr((if vertical { from.x - e } else { from.x.min(to.x) }) * INVERSE);
        let d = fr((if vertical { from.x + e } else { from.x.max(to.x) }) * INVERSE);
        let c = fr((if vertical { from.y.min(to.y) } else { from.y - e }) * INVERSE);
        let f = fr((if vertical { from.y.max(to.y) } else { from.y + e }) * INVERSE);
        let first_x = o.ceil().max(0.0);
        let last_x = (d.ceil() - 1.0).min(self.width as f64 - 1.0);
        let first_y = c.ceil().max(0.0);
        let last_y = (f.ceil() - 1.0).min(self.height as f64 - 1.0);
        if first_x > last_x || first_y > last_y {
            return;
        }
        let (first_x, last_x, first_y, last_y) = (first_x as usize, last_x as usize, first_y as usize, last_y as usize);
        if vertical {
            let p = fr(from.x - first_x as f64 * STEP);
            for y in first_y..=last_y {
                let mut v = p;
                for x in first_x..=last_x {
                    self.set_if_nearer(y * self.width + x, -v.abs());
                    v = fr(v - STEP);
                }
            }
        } else {
            let mut p = fr(from.y - first_y as f64 * STEP);
            for y in first_y..=last_y {
                let v = -p.abs();
                for x in first_x..=last_x {
                    self.set_if_nearer(y * self.width + x, v);
                }
                p = fr(p - STEP);
            }
        }
    }

    fn winding_signs(&mut self, lines: &[Line]) {
        let mut winding = vec![0i8; self.width * self.height];
        for line in lines {
            self.winding_line(line, &mut winding);
        }
        for y in 0..self.height {
            let mut sum = 0i32;
            for x in 0..self.width {
                let index = y * self.width + x;
                sum = (sum + winding[index] as i32) & 255;
                if sum != 0 {
                    self.values[index] = -self.values[index];
                }
            }
        }
    }

    fn winding_line(&self, line: &Line, winding: &mut [i8]) {
        let r = fr(line.from.x * INVERSE);
        let a = fr(line.to.x * INVERSE);
        let s = bias_scan_y(fr(line.from.y * INVERSE));
        let o = bias_scan_y(fr(line.to.y * INVERSE));
        let (d, c) = (s.trunc(), o.trunc());
        if d == c || (s < 0.0 && o < 0.0) {
            return;
        }
        let down = o > s;
        let first = if (if down { s } else { o }) >= 0.0 { (if down { d } else { c }) + 1.0 } else { 0.0 };
        let last = (if down { c } else { d }).min(self.height as f64 - 1.0);
        if first > last {
            return;
        }
        let u = fr(a - r);
        let p = fr(1.0 / (o - s));
        let m = fr((first - s) * p);
        let v = fr(u * p);
        let mut w = fr(u * m + r + 1.0);
        let step: i8 = if down { 1 } else { -1 };
        for y in first as usize..=last as usize {
            let x = w.trunc();
            if x >= 0.0 && x < self.width as f64 {
                let index = y * self.width + x as usize;
                winding[index] = winding[index].wrapping_add(step);
            }
            w = fr(w + v);
        }
    }
}

fn bias_scan_y(i: f64) -> f64 {
    let e = i.trunc();
    let mut t = e - i;
    if t < 0.0 {
        t = -e - i;
    }
    if fr(t) <= fr(1e-8) { fr(i - SCAN_Y_BIAS) } else { i }
}

pub fn grayscale_distances(lines: &[Line], width: usize, height: usize, outside: f64, inside: f64) -> Distances {
    let reach = fr(fr(outside).abs().max(fr(inside).abs()));
    let mut grid = Distances { width, height, values: vec![FAR_DISTANCE as f32; width * height] };
    if reach != 0.0 {
        for line in lines {
            grid.line_rectangle(line, reach);
        }
        for line in lines {
            grid.endpoint(line.to, reach);
        }
    }
    grid.winding_signs(lines);
    grid
}
