use super::drawing::{Image, Sprite};
use super::spiral::walk;
use super::{DrawMode, Floor, FloorDrawing, Size, StrokeKind};

const TILES: [(i32, i32); 9] = [(0, 0), (1, 0), (1, -1), (-10, -10), (10, 10), (10, -10), (-10, 10), (3, -7), (-4, 5)];
const PARAMS: [i32; 14] = [7, 0, 0, 32768, 0, 67_108_864, 0, 0, 0, 0, 0, 268_435_456, 65536, 16_777_232];
const EXTENT: (i32, i32) = (18, 9);

fn floor(tiles: &[(i32, i32)]) -> Floor {
    let mut floor = Floor::default();
    for &tile in tiles {
        floor.set(tile, true);
    }
    floor
}

fn drawing(size: Size, tiles: &[(i32, i32)]) -> FloorDrawing {
    let mut drawing = FloorDrawing::default();
    drawing.open(floor(tiles), size);
    drawing
}

fn occupied(drawing: &FloorDrawing) -> Vec<(i32, i32)> {
    let span = || -10..=10;
    span().flat_map(|x| span().map(move |y| (x, y))).filter(|&tile| drawing.floor().is_occupied(tile)).collect()
}

#[test]
fn the_spiral_leaves_the_centre_and_ends_in_a_corner() {
    assert_eq!(walk(3), [(0, 0), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1)]);
    let tiles = walk(21);
    assert_eq!((tiles.len(), tiles[49], tiles[200], tiles[440]), (441, (4, 3), (-7, -3), (10, 10)));
}

#[test]
fn tiles_travel_as_the_bits_of_the_spiral() {
    assert_eq!(floor(&TILES).params(), PARAMS);
    assert_eq!(Floor::parse(&PARAMS), floor(&TILES));
    let mut all = Floor::default();
    for tile in walk(21) {
        all.set(tile, true);
    }
    let params = all.params();
    assert_eq!((params[0], params[13]), (-1, 0x1FF_FFFF));
    assert_eq!(Floor::parse(&params), all);
    assert_eq!(Floor::parse(&[1]), floor(&[(0, 0)]));
    assert_eq!(Floor::parse(&[]), Floor::default());
}

#[test]
fn tiles_outside_the_small_grid_force_the_big_one() {
    assert_eq!(drawing(Size::Small, &[(5, -5)]).size(), Size::Small);
    assert_eq!(drawing(Size::Small, &[(6, 0)]).size(), Size::Big);
    assert_eq!(drawing(Size::Big, &[]).size(), Size::Big);
}

#[test]
fn a_stroke_fills_the_tiles_between_two_moves() {
    let mut d = drawing(Size::Small, &[]);
    d.press((5, 5), StrokeKind::Line);
    assert!(!d.drag((5, 5)));
    assert!(d.drag((8, 5)));
    d.release();
    assert!(!d.drag((9, 9)));
    assert_eq!(occupied(&d), [(0, 0), (1, 0), (2, 0), (3, 0)]);
    d.set_mode(DrawMode::Remove);
    d.press((6, 5), StrokeKind::Line);
    d.drag((-3, 40));
    assert_eq!(occupied(&d), [(0, 0), (2, 0), (3, 0)]);
}

#[test]
fn a_rectangle_follows_the_pointer_until_it_is_released() {
    let mut d = drawing(Size::Big, &[(9, 9)]);
    d.press((10, 10), StrokeKind::Rectangle);
    d.drag((12, 13));
    assert_eq!(occupied(&d).len(), 13);
    d.drag((9, 11));
    assert_eq!(occupied(&d), [(-1, 0), (-1, 1), (0, 0), (0, 1), (9, 9)]);
    d.release();
    d.set_mode(DrawMode::Remove);
    d.press((9, 10), StrokeKind::Rectangle);
    d.drag((10, 10));
    assert_eq!(occupied(&d), [(-1, 1), (0, 1), (9, 9)]);
}

#[test]
fn the_reference_tile_moves_without_touching_the_floor() {
    let mut d = drawing(Size::Small, &[]);
    d.set_mode(DrawMode::Root);
    d.press((0, 10), StrokeKind::Rectangle);
    assert_eq!(d.root(), (-5, 5));
    d.drag((1, 9));
    assert_eq!(d.root(), (-4, 4));
    d.drag((1, 11));
    assert_eq!((d.root(), occupied(&d).len()), ((-4, 5), 0));
}

#[test]
fn the_picture_places_every_tile_and_border() {
    let mut d = drawing(Size::Small, &[(0, 0)]);
    let small = d.picture(|_| EXTENT);
    assert_eq!((small.width, small.height, small.sprites.len()), (210, 105, 11 * 11 + 1 + 48));
    let taken: Vec<&Sprite> = small.sprites.iter().filter(|s| s.image == Image::Taken).collect();
    assert_eq!(taken, [&Sprite { image: Image::Taken, x: 96, y: 48 }]);
    assert!(small.sprites.contains(&Sprite { image: Image::Root, x: 96, y: 48 }));
    assert!(small.sprites.contains(&Sprite { image: Image::Border(7), x: 96, y: 0 }));
    d.set_root((i32::MIN, 0));
    assert!(d.picture(|_| EXTENT).sprites.iter().all(|s| s.image != Image::Root));
    d.set_root((6, 0));
    assert!(d.picture(|_| EXTENT).sprites.iter().all(|s| s.image != Image::Root));
    d.set_size(Size::Big);
    let big = d.picture(|_| EXTENT);
    assert_eq!((big.width, big.height, big.sprites.len()), (370, 185, 21 * 21 + 1 + 88));
}

#[test]
fn a_click_finds_the_tile_drawn_under_it() {
    for (size, tile) in [(Size::Small, (5, 5)), (Size::Small, (0, 10)), (Size::Big, (20, 3))] {
        let radius = size.radius();
        let d = drawing(size, &[(tile.0 - radius, tile.1 - radius)]);
        let picture = d.picture(|_| EXTENT);
        let shown = picture.sprites.iter().find(|s| s.image == Image::Taken).unwrap();
        assert_eq!(d.tile_at(shown.x + EXTENT.0 / 2, shown.y + EXTENT.1 / 2, picture.width), tile);
    }
}
