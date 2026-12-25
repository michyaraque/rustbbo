use glam::{DVec2, DVec3};

const Z_SCALE: f64 = 0.816_496_580_927_726;
const CLIP: f64 = 500.0;

#[derive(Debug, Clone, Copy)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

#[derive(Debug, Clone)]
pub struct RoomGeometry {
    scale: f64,
    x_axis: DVec3,
    y_axis: DVec3,
    z_axis: DVec3,
    depth_axis: DVec3,
    location: DVec3,
    displacements: Vec<((i32, i32, i32), DVec3)>,
}

fn basis(degrees: DVec3) -> (DVec3, DVec3, DVec3) {
    let (c, f, l) = (degrees.x.to_radians(), degrees.y.to_radians(), degrees.z.to_radians());
    let (s, o, d) = (DVec3::Y, DVec3::Z, DVec3::X);
    let u = s * c.cos() + d * -c.sin();
    let m = s * c.sin() + d * c.cos();
    let mut x = u;
    let mut y = o * f.cos() + m * f.sin();
    let z = o * -f.sin() + m * f.cos();
    if l != 0.0 {
        let (rx, ry) = (x * l.cos() + y * l.sin(), -x * l.sin() + y * l.cos());
        x = rx;
        y = ry;
    }
    (x, y, z)
}

pub fn round_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn tile_of(at: DVec3) -> (i32, i32, i32) {
    let [x, y, z] = at.to_array().map(|value| round_up(value) as i32);
    (x, y, z)
}

impl RoomGeometry {
    pub const ZOOMED_IN: f64 = 64.0;
    pub const ZOOMED_OUT: f64 = 32.0;

    pub fn new(scale: f64) -> Self {
        Self::with_angles(scale, DVec3::new(-135.0, 30.0, 0.0), DVec3::new(-135.0, 0.5, 0.0))
    }

    pub fn with_angles(scale: f64, direction: DVec3, depth_direction: DVec3) -> Self {
        let (x_axis, y_axis, z_axis) = basis(direction);
        let depth_axis = basis(depth_direction).2;
        Self {
            scale: scale * 0.5f64.sqrt(),
            x_axis,
            y_axis,
            z_axis,
            depth_axis,
            location: DVec3::new(0.0, 0.0, 0.0),
            displacements: Vec::new(),
        }
    }

    pub fn turn(&mut self, direction: DVec3, depth_direction: DVec3) {
        (self.x_axis, self.y_axis, self.z_axis) = basis(direction);
        self.depth_axis = basis(depth_direction).2;
    }

    pub fn scale(&self) -> f64 {
        self.scale / 0.5f64.sqrt()
    }

    pub fn set_location(&mut self, location: DVec3) {
        self.location = DVec3::new(location.x, location.y, location.z / Z_SCALE);
    }

    pub fn direction_axis(&self) -> DVec3 {
        self.z_axis
    }

    pub fn set_displacement(&mut self, tile: DVec3, offset: DVec3) {
        let key = tile_of(tile);
        self.displacements.retain(|(k, _)| *k != key);
        self.displacements.push((key, offset));
    }

    fn relative(&self, w: DVec3) -> DVec3 {
        let t = w - self.location;
        DVec3::new(t.x, t.y, t.z * Z_SCALE)
    }

    pub fn depth(&self, w: DVec3) -> f64 {
        let key = tile_of(w);
        let w = match self.displacements.iter().find(|(k, _)| *k == key) {
            Some((_, d)) => w + *d,
            None => w,
        };
        self.relative(w).dot(self.depth_axis) / self.depth_axis.length()
    }

    pub fn screen(&self, w: DVec3) -> Option<Projected> {
        let t = self.relative(w);
        let raw_depth = t.dot(self.depth_axis) / self.depth_axis.length();
        if !(-CLIP..=CLIP).contains(&raw_depth) {
            return None;
        }
        Some(Projected {
            x: t.dot(self.x_axis) / self.x_axis.length() * self.scale,
            y: -t.dot(self.y_axis) / self.y_axis.length() * self.scale,
            depth: self.depth(w),
        })
    }

    pub fn screen_point(&self, w: DVec3) -> DVec2 {
        let t = self.relative(w);
        DVec2::new(t.dot(self.x_axis) * self.scale, -t.dot(self.y_axis) * self.scale)
    }

    pub fn coordinate_position(&self, v: DVec3) -> DVec3 {
        DVec3::new(v.dot(self.x_axis), v.dot(self.y_axis), v.dot(self.z_axis))
    }

    pub fn plane_position(&self, screen: DVec2, loc: DVec3, left: DVec3, right: DVec3) -> Option<DVec2> {
        let scales = DVec3::new(1.0, 1.0, Z_SCALE);
        let (s, o) = (screen.x / self.scale, -screen.y / self.scale);
        let origin = self.location * scales + self.x_axis * s + self.y_axis * o;
        let (l, r, p) = (left * scales, right * scales, loc * scales);
        let normal = l.cross(r);
        let denom = self.z_axis.dot(normal);
        if denom.abs() < 1e-5 {
            return None;
        }
        let t = (p - origin).dot(normal) / denom;
        let hit = origin + self.z_axis * t - p;
        let u = hit.dot(l) / l.length() / l.length() * left.length();
        let v = hit.dot(r) / r.length() / r.length() * right.length();
        Some(DVec2::new(u, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn matches_closed_form() {
        let mut g = RoomGeometry::new(64.0);
        g.set_location(DVec3::new(10.0, 10.0, 0.0));
        let p = g.screen(DVec3::new(11.0, 10.0, 0.0)).unwrap();
        assert!(close(p.x, 32.0) && close(p.y, 16.0), "{p:?}");
        let p = g.screen(DVec3::new(10.0, 11.0, 0.0)).unwrap();
        assert!(close(p.x, -32.0) && close(p.y, 16.0), "{p:?}");
        let p = g.screen(DVec3::new(10.0, 10.0, 1.0)).unwrap();
        assert!(close(p.x, 0.0) && close(p.y, -32.0), "{p:?}");
        let near = g.screen(DVec3::new(12.0, 12.0, 0.0)).unwrap().depth;
        let far = g.screen(DVec3::new(9.0, 9.0, 0.0)).unwrap().depth;
        assert!(near < far);
        assert!(close(g.scale(), 64.0));
    }

    #[test]
    fn inverts_onto_floor_plane() {
        let mut g = RoomGeometry::new(64.0);
        g.set_location(DVec3::new(10.0, 10.0, 0.0));
        let loc = DVec3::new(6.0, 6.0, 1.0);
        let (left, right) = (DVec3::new(-4.0, 0.0, 0.0), DVec3::new(0.0, -4.0, 0.0));
        let target = DVec3::new(4.25, 3.5, 1.0);
        let s = g.screen(target).unwrap();
        let uv = g.plane_position(DVec2::new(s.x, s.y), loc, left, right).unwrap();
        let back = loc + left * (uv.x / left.length()) + right * (uv.y / right.length());
        assert!((back - target).length() < 1e-6, "{back:?}");
    }
}
