use glam::DVec3;

use crate::geometry::RoomGeometry;
use crate::planes::{PlaneData, PlaneKind};
use crate::scene::{PlaneShape, plane_shape};

pub const COLOR: u32 = 0xFF_FF_00;
const CORNER: DVec3 = DVec3::new(-0.5, -0.5, 0.0);
const TURNED: [i32; 2] = [90, 270];

pub fn shape(geometry: &RoomGeometry, at: DVec3, depth: f64, (width, length): (f64, f64), direction: i32) -> Option<PlaneShape> {
    let (width, length) = if TURNED.contains(&direction) { (length, width) } else { (width, length) };
    let (left, right) = (DVec3::new(width, 0.0, 0.0), DVec3::new(0.0, length, 0.0));
    let loc = at + CORNER;
    let plane = PlaneData { kind: PlaneKind::Floor, loc, left, right, normal: left.cross(right), secondary: Vec::new() };
    let corners = [loc, loc + right, loc + left, loc + left + right];
    let farthest = corners.map(|corner| geometry.depth(corner)).into_iter().fold(f64::MIN, f64::max);
    Some(PlaneShape { sort: depth + farthest - geometry.depth(at), color: COLOR, ..plane_shape(geometry, 0, &plane)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuboids_cover_their_tiles_and_swap_their_sides_when_turned() {
        let geometry = RoomGeometry::new(64.0);
        let sides = |direction| {
            let shape = shape(&geometry, DVec3::new(3.0, 3.0, 0.0), 10.0, (2.0, 1.0), direction).expect("a visible plane");
            (shape.left_len, shape.right_len, shape.sort > 10.0)
        };
        assert_eq!(sides(0), (2.0, 1.0, true));
        assert_eq!(sides(90), (1.0, 2.0, true));
    }
}
