use glam::{DVec2, DVec3};
use proto::messages::LeaderboardLocation;
use room::geometry::RoomGeometry;

use crate::host::Screen;

const BASE_GEOMETRY_SCALE: f64 = 64.0;
const MIN_OFFSET_X: i32 = -32;
const MAX_OFFSET_X: i32 = 32;

fn js_round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

pub fn center(screen: &Screen) -> DVec2 {
    DVec2::from_array(screen.center().map(f64::from))
}

pub fn seen(point: DVec2, screen: &Screen) -> DVec2 {
    if screen.mirrored { center(screen) * 2.0 - point } else { point }
}

pub fn scale(geometry: &RoomGeometry) -> f64 {
    geometry.scale() / BASE_GEOMETRY_SCALE
}

fn tile_center(geometry: &RoomGeometry, x: i32, y: i32, center: DVec2) -> DVec2 {
    geometry.screen_point(DVec3::new(x as f64 + 0.5, y as f64 + 0.5, 0.0)) + center
}

pub fn project(geometry: &RoomGeometry, location: LeaderboardLocation, center: DVec2) -> DVec2 {
    let s = scale(geometry);
    let point = tile_center(geometry, location.tile_x, location.tile_y, center);
    DVec2::new(point.x + location.offset_x as f64 * s, point.y - location.altitude as f64 * s)
}

pub fn window_position(anchor: DVec2, size: (i32, i32)) -> (i32, i32) {
    ((anchor.x - size.0 as f64 / 2.0).round() as i32, (anchor.y - size.1 as f64).round() as i32)
}

pub fn screen_anchor(position: (i32, i32), size: (i32, i32)) -> DVec2 {
    DVec2::new(position.0 as f64 + size.0 as f64 / 2.0, position.1 as f64 + size.1 as f64)
}

pub fn unproject(geometry: &RoomGeometry, anchor: DVec2, center: DVec2) -> Option<LeaderboardLocation> {
    let s = scale(geometry);
    if s == 0.0 {
        return None;
    }
    let plane = geometry.plane_position(anchor - center, DVec3::ZERO, DVec3::X, DVec3::Y)?;
    let (mut x, mut y) = (plane.x.floor() as i32, plane.y.floor() as i32);
    let mut tile = tile_center(geometry, x, y, center);
    let along = (anchor.x - tile.x) / s;
    let mut offset = js_round(along);
    if !(MIN_OFFSET_X..=MAX_OFFSET_X).contains(&offset) {
        let right = (tile_center(geometry, x + 1, y, center).x - tile.x) / s;
        let down = (tile_center(geometry, x, y + 1, center).x - tile.x) / s;
        let horizontal = right.abs() >= down.abs();
        let step = if horizontal { right } else { down };
        if step == 0.0 {
            return None;
        }
        let mut tiles = js_round(along / step);
        if tiles == 0 {
            tiles = if along * step > 0.0 { 1 } else { -1 };
        }
        if horizontal {
            x += tiles;
        } else {
            y += tiles;
        }
        tile = tile_center(geometry, x, y, center);
        offset = js_round((anchor.x - tile.x) / s);
    }
    let altitude = js_round((tile.y - anchor.y) / s);
    Some(LeaderboardLocation { tile_x: x, tile_y: y, offset_x: offset, altitude })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirrored_room_turns_its_boards_around_the_centre_and_back() {
        let screen = Screen { width: 1000, height: 600, ..Screen::default() };
        let point = center(&screen) + DVec2::new(40.0, -25.0);
        assert_eq!(seen(point, &screen), point);
        let mirrored = Screen { mirrored: true, ..screen };
        assert_eq!(seen(point, &mirrored), center(&mirrored) + DVec2::new(-40.0, 25.0));
        assert_eq!(seen(seen(point, &mirrored), &mirrored), point);
    }

    #[test]
    fn a_projected_location_comes_back_from_its_anchor() {
        let geometry = RoomGeometry::new(64.0);
        let center = DVec2::new(550.0, 360.0);
        for location in [
            LeaderboardLocation { tile_x: 5, tile_y: 10, offset_x: 0, altitude: 0 },
            LeaderboardLocation { tile_x: 3, tile_y: 4, offset_x: -12, altitude: 0 },
            LeaderboardLocation { tile_x: 8, tile_y: 2, offset_x: 20, altitude: 0 },
        ] {
            let anchor = project(&geometry, location, center);
            assert_eq!(unproject(&geometry, anchor, center), Some(location));
        }
        let raised = project(&geometry, LeaderboardLocation { tile_x: 3, tile_y: 4, offset_x: -12, altitude: 30 }, center);
        let found = unproject(&geometry, raised, center).unwrap();
        assert_eq!(project(&geometry, found, center), raised);
        let size = (460, 400);
        let anchor = DVec2::new(300.0, 500.0);
        assert_eq!(screen_anchor(window_position(anchor, size), size), anchor);
    }
}
