use glam::{DVec2, DVec3};
use proto::messages::{PictureColumn, PictureMask, PicturePlane, PicturePoint};
use room::materials::{PlaneDrawing, RoomMaterials};
use room::planes::PlaneKind;
use room::scene::PlaneShape;

use super::Area;
use crate::modules::game_room::RoomView;
use crate::scene::capture::RoomShot;
use crate::scene::painter::multiply;

const SPRITE_DEPTH: f64 = 1.776104;
const PLANE_DEPTH: f64 = 2.31743;
const SMALL_SCALE: f64 = 32.0;

struct DoorMask {
    name: &'static str,
    registration: (i32, i32),
}

const DOOR_LARGE: DoorMask = DoorMask { name: "door_64", registration: (16, 86) };
const DOOR_SMALL: DoorMask = DoorMask { name: "door_32", registration: (8, 42) };

fn point(at: DVec2) -> PicturePoint {
    PicturePoint { x: at.x as i32, y: at.y as i32 }
}

fn sorted(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> [PicturePoint; 4] {
    let crossed = a.x == b.x || (a.x != c.x && ((b.x < a.x && b.y > a.y) || (b.x > a.x && b.y < a.y)));
    let mut quad = if crossed { [a, c, b, d] } else { [a, b, c, d] };
    if quad[0].x < quad[1].x {
        quad.swap(0, 1);
        quad.swap(2, 3);
    }
    if quad[0].y < quad[2].y {
        quad.swap(0, 2);
        quad.swap(1, 3);
    }
    quad.map(point)
}

fn outside(corners: &[DVec2; 4], size: DVec2) -> bool {
    let beyond = |value: fn(&DVec2) -> f64, limit: f64| corners.iter().all(|c| value(c) < 0.0) || corners.iter().all(|c| value(c) >= limit);
    beyond(|c| c.x, size.x) || beyond(|c| c.y, size.y)
}

fn door_mask(view: &RoomView, shape: &PlaneShape, normal: DVec3) -> Option<PictureMask> {
    let (door, plane) = (view.door?, view.plane(shape.index)?);
    view.door_hole(shape.index)?;
    let scale = view.geometry.scale();
    let mask = if scale <= SMALL_SCALE { DOOR_SMALL } else { DOOR_LARGE };
    let from = DVec3::new(door.x, door.y, door.z) - plane.loc;
    let along = |side: DVec3| from.dot(side) / side.length_squared();
    let unit = scale / 2.0;
    let edge = |length: f64, share: f64| (length * unit * (1.0 - share)).trunc() as i32;
    let location = PicturePoint {
        x: edge(shape.left_len, along(plane.left)) - mask.registration.0,
        y: edge(shape.right_len, along(plane.right)) - mask.registration.1,
    };
    Some(PictureMask { name: mask.name.into(), location, flip_h: normal.x < 0.0, flip_v: false })
}

pub fn drawn(
    shot: &RoomShot,
    view: &RoomView,
    materials: &RoomMaterials,
    first_sprite: Option<f64>,
    sprite_count: usize,
    area: &Area,
) -> Vec<PicturePlane> {
    let size = DVec2::new(f64::from(area.view.w), f64::from(area.view.h));
    let shift = DVec2::new(
        f64::from(shot.center[0] + area.shift[0]) - f64::from(area.view.x),
        f64::from(shot.center[1] + area.shift[1]) - f64::from(area.view.y),
    );
    let scale = view.geometry.scale();
    let mut planes = Vec::new();
    for shape in view.shapes() {
        let Some(plane) = view.plane(shape.index) else { continue };
        let corners = [plane.loc, plane.loc + plane.left, plane.loc + plane.right, plane.loc + plane.left + plane.right]
            .map(|corner| view.geometry.screen_point(corner) + shift);
        if outside(&corners, size) {
            continue;
        }
        let [a, b, c, d] = corners;
        let corner_points = sorted(a, b, c, d);
        let normal = view.geometry.coordinate_position(shape.normal.normalize_or_zero());
        let type_id = if shape.kind == PlaneKind::Floor { &view.floor_type } else { &view.wall_type };
        let width = (shape.left_len * scale / 2.0).round() as i32;
        let tint = multiply(shape.color, shot.planes_tint);
        let textured = shape.kind == PlaneKind::Floor || (shape.left_len >= 1.0 && shape.right_len >= 1.0);
        let mut drawings = materials.drawings(shape.kind, type_id, scale as u16, normal, (width, view.plane_seed(shape.index)));
        if !textured {
            for drawing in &mut drawings {
                (drawing.bottom_aligned, drawing.columns) = (false, Vec::new());
            }
        }
        if drawings.is_empty() {
            drawings.push(PlaneDrawing { color: 0xFF_FF_FF, bottom_aligned: false, columns: Vec::new() });
        }
        let masks: Vec<PictureMask> = door_mask(view, shape, normal).into_iter().collect();
        planes.extend(drawings.into_iter().map(|drawing| PicturePlane {
            z: shape.sort,
            corner_points,
            color: multiply(drawing.color, tint),
            masks: masks.clone(),
            bottom_aligned: drawing.bottom_aligned,
            tex_cols: drawing
                .columns
                .into_iter()
                .map(|names| PictureColumn { asset_names: names.iter().map(ToString::to_string).collect() })
                .collect(),
        }));
    }
    let nearest = match (planes.first(), first_sprite) {
        (Some(plane), Some(sprite)) => plane.z.max(sprite),
        (Some(plane), None) => plane.z,
        (None, sprite) => sprite.unwrap_or_default(),
    };
    let [zero, right, bottom] = [DVec2::ZERO, DVec2::new(size.x, 0.0), DVec2::new(0.0, size.y)];
    let background = PicturePlane {
        z: nearest + sprite_count as f64 * SPRITE_DEPTH + planes.len() as f64 * PLANE_DEPTH,
        corner_points: sorted(zero, right, bottom, size),
        color: shot.background,
        masks: Vec::new(),
        bottom_aligned: false,
        tex_cols: Vec::new(),
    };
    planes.insert(0, background);
    planes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_start_at_the_bottom_right() {
        let at = |x: f64, y: f64| DVec2::new(x, y);
        let flat = sorted(at(0.0, 0.0), at(320.0, 0.0), at(0.0, 320.0), at(320.0, 320.0));
        assert_eq!(flat.map(|p| (p.x, p.y)), [(320, 320), (0, 320), (320, 0), (0, 0)]);
        let wall = sorted(at(100.0, 50.0), at(40.0, 80.0), at(100.0, 10.0), at(40.0, 40.0));
        assert_eq!(wall.map(|p| (p.x, p.y)), [(100, 50), (40, 80), (100, 10), (40, 40)]);
    }

    #[test]
    fn planes_beyond_one_edge_are_left_out() {
        let corners = |x: f64| [DVec2::new(x, 5.0), DVec2::new(x + 9.0, 5.0), DVec2::new(x, 9.0), DVec2::new(x + 9.0, 9.0)];
        let size = DVec2::splat(100.0);
        assert!(outside(&corners(-10.0), size) && outside(&corners(100.0), size));
        assert!(!outside(&corners(-5.0), size) && !outside(&corners(95.0), size));
    }
}
