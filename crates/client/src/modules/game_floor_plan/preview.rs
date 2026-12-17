use super::plan::FloorPlan;

pub const TILE_ASSETS: [&str; 17] = [
    "tile_preview_0_png",
    "tile_preview_1_png",
    "tile_preview_2_png",
    "tile_preview_3_png",
    "tile_preview_4_png",
    "tile_preview_5_png",
    "tile_preview_6_png",
    "tile_preview_7_png",
    "tile_preview_8_png",
    "tile_preview_9_png",
    "tile_preview_a_png",
    "tile_preview_b_png",
    "tile_preview_c_png",
    "tile_preview_d_png",
    "tile_preview_e_png",
    "tile_preview_f_png",
    "tile_preview_entry_png",
];
const ENTRY: u8 = TILE_ASSETS.len() as u8 - 1;
const FLAT: u8 = 15;
const TILE_PAD: i32 = 18;
const MAX_SIZE: i32 = 4095;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewTile {
    pub x: i32,
    pub y: i32,
    pub kind: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<PreviewTile>,
}

fn canvas_point(x: i32, y: i32, height: i32) -> (i32, i32) {
    (8 * (x - y), 4 * (x + y) - 8 * height)
}

fn kind(plan: &FloorPlan, x: i32, y: i32, height: i32) -> u8 {
    let up = height + 1;
    let raised = |dx: i32, dy: i32| plan.height_at(x + dx, y + dy) == up;
    let corner = |a: (i32, i32), b: (i32, i32), c: (i32, i32)| raised(a.0, a.1) || raised(b.0, b.1) || raised(c.0, c.1);
    let mut kind = 0;
    if corner((-1, -1), (0, -1), (-1, 0)) {
        kind |= 1;
    }
    if corner((1, -1), (0, -1), (1, 0)) {
        kind |= 2;
    }
    if corner((-1, 1), (0, 1), (-1, 0)) {
        kind |= 4;
    }
    if corner((1, 1), (0, 1), (1, 0)) {
        kind |= 8;
    }
    if kind == FLAT {
        kind = 0;
    }
    if plan.is_entry(x, y) {
        kind = ENTRY;
    }
    kind
}

pub fn build(plan: &FloorPlan, out: &mut Preview) {
    out.tiles.clear();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 0..plan.height().max(0) {
        for x in 0..plan.width().max(0) {
            let height = plan.height_at(x, y);
            if height < 0 {
                continue;
            }
            let (px, py) = canvas_point(x, y, height);
            (min_x, min_y, max_x, max_y) = (min_x.min(px), min_y.min(py), max_x.max(px), max_y.max(py));
            out.tiles.push(PreviewTile { x: px, y: py, kind: kind(plan, x, y, height) });
        }
    }
    if out.tiles.is_empty() {
        (out.width, out.height) = (0, 0);
        return;
    }
    for t in &mut out.tiles {
        (t.x, t.y) = (t.x - min_x, t.y - min_y);
    }
    out.width = (max_x - min_x + TILE_PAD).min(MAX_SIZE);
    out.height = (max_y - min_y + TILE_PAD).min(MAX_SIZE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(text: &str) -> Preview {
        let mut plan = FloorPlan::default();
        plan.load(text);
        let mut out = Preview::default();
        build(&plan, &mut out);
        out
    }

    #[test]
    fn steps_pick_the_corner_tiles_facing_higher_neighbours() {
        let p = preview("xxx\rx01\rx00\r");
        let kinds: Vec<u8> = p.tiles.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, vec![2 | 8, 0, 2, 1 | 2]);
        assert_eq!((p.width, p.height), (16 + 18, 12 + 18));
    }

    #[test]
    fn a_sunken_tile_surrounded_on_every_side_is_drawn_flat() {
        let p = preview("xxxx\rx111\rx101\rx111\r");
        assert_eq!(p.tiles[4].kind, 0);
    }

    #[test]
    fn empty_maps_preview_nothing() {
        assert_eq!(preview("xx\rxx\r"), Preview::default());
    }
}
