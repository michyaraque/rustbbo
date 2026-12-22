use super::*;
use crate::heightmap::FloorMap;

const FLAT: &str = "xxxxx\rx0000\rx0000\rx0000\r";

fn area(x: i32, y: i32, width: i32, length: i32) -> TileArea {
    TileArea { x, y, width, length }
}

fn covered(planes: &[PlaneData]) -> f64 {
    planes.iter().filter(|p| p.normal.z != 0.0).map(|p| p.left.length() * p.right.length()).sum()
}

#[test]
fn an_area_covers_only_its_floor_tiles() {
    let mut planes = FloorMap::parse(FLAT, false, -1).planes_with_holes(1.0, 1.0, &[]);
    let before = planes.planes.len();
    let inner = planes.area_planes(area(2, 1, 2, 2));
    assert_eq!(covered(&inner), 4.0);
    let top = inner.iter().find(|p| p.normal.z != 0.0).unwrap();
    assert_eq!((top.loc.x, top.loc.y), (3.5, 2.5));
    assert_eq!(planes.planes.len(), before);
    assert_eq!(covered(&planes.area_planes(area(0, 0, 3, 2))), 2.0);
    assert!(planes.area_planes(area(0, 0, 0, 0)).is_empty());
    assert_eq!(covered(&planes.area_planes(area(-5, 2, 100, 100))), 8.0);
}

#[test]
fn an_area_only_has_sides_where_the_floor_ends() {
    let mut planes = FloorMap::parse(FLAT, false, -1).planes_with_holes(1.0, 1.0, &[]);
    assert_eq!(planes.area_planes(area(2, 2, 1, 1)).len(), 1);
    assert_eq!(planes.area_planes(area(4, 3, 1, 1)).len(), 3);
}
