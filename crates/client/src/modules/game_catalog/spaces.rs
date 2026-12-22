use glam::DVec3;
use render::{Clip, Quad, TexRect};
use room::heightmap::FloorMap;

use crate::engine::compose::Compositions;
use crate::host::Boot;
use crate::imaging::furni_image::{FurniImages, FurniLook, is_loaded};
use crate::imaging::still::Outcome;
use crate::imaging::image_box::extent;
use crate::scene::preview::{LandscapeImages, Placement, RoomPreview, Subject, WALL_SPOT};

pub const CANVAS: &str = "catalog_floor_preview_example";
pub const GROUPS: [&str; 3] = ["group.walls", "group.floors", "group.views"];
const MODEL: &str = "xxxxxxxx\rx000000x\rx000000x\rx000000x\rx000000x\rx000000x\rx000000x\rxxxxxxxx";
const FREE_WALLS: i32 = -1;
const WALL_HEIGHT: f64 = 6.0;
const WINDOW: &str = "window_double_default";
const WINDOW_DIRECTION: i32 = 180;
const VIEW_DIRECTION: i32 = 90;
const WINDOW_SPOT: DVec3 = DVec3::new(2.5, 0.5, 2.0);
const ROOM_OFFSET: (i32, i32) = (-45, 20);
const WINDOW_OFFSET: (i32, i32) = (4, 30);

pub struct SpacesPreview {
    room: RoomPreview,
    images: FurniImages,
    window: Vec<Quad>,
}

impl Default for SpacesPreview {
    fn default() -> Self {
        let floor = FloorMap::parse(MODEL, false, FREE_WALLS).with_wall_height(WALL_HEIGHT);
        Self { room: RoomPreview::with_floor(floor), images: FurniImages::default(), window: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, Hash)]
pub struct Surfaces<'a> {
    pub floor: &'a str,
    pub wall: &'a str,
    pub landscape: &'a str,
}

fn room_extent(quads: &[Quad]) -> Option<[f32; 4]> {
    quads
        .iter()
        .flat_map(|q| {
            let [x, y] = q.origin;
            let (a, b) = (q.axis_x, q.axis_y);
            [[x, y], [x + a[0], y + a[1]], [x + b[0], y + b[1]], [x + a[0] + b[0], y + a[1] + b[1]]]
        })
        .map(|[x, y]| [x, y, x, y])
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

fn room_corner(canvas: (i32, i32), room: (i32, i32)) -> (i32, i32) {
    ((canvas.0 - room.0) / 2 + ROOM_OFFSET.0, (canvas.1 - room.1) / 2 + ROOM_OFFSET.1)
}

fn window_corner(canvas: (i32, i32), height: i32) -> (i32, i32) {
    (canvas.0 / 2 + ROOM_OFFSET.0 + WINDOW_OFFSET.0, canvas.1 / 2 + ROOM_OFFSET.1 - height + WINDOW_OFFSET.1)
}

fn place(quads: &mut [Quad], [left, top, _, _]: [f32; 4], corner: (i32, i32), clip: Clip) {
    let (dx, dy) = ((corner.0 as f32 - left).round(), (corner.1 as f32 - top).round());
    for quad in quads {
        *quad = quad.translated(dx, dy).clip(clip);
    }
}

impl SpacesPreview {
    pub fn paint(
        &mut self,
        boot: &Boot,
        images: LandscapeImages,
        white: TexRect,
        surfaces: Surfaces,
        canvas: (i32, i32),
        out: &mut Vec<Quad>,
    ) -> Outcome {
        let clip = Clip::Rect { x: 0.0, y: 0.0, w: canvas.0 as f32, h: canvas.1 as f32 };
        self.room.set_surfaces(Some(surfaces.floor), Some(surfaces.wall));
        self.room.set_landscape(Some(surfaces.landscape));
        self.room.open_wall(WINDOW, WINDOW_SPOT);
        let LandscapeImages { assets, compositions } = images;
        let room = self.room.paint_landscape(boot, LandscapeImages { assets: &mut *assets, compositions }, white, canvas, None, out);
        if let Some(area) = room_extent(out) {
            let size = ((area[2] - area[0]).round() as i32, (area[3] - area[1]).round() as i32);
            place(out, area, room_corner(canvas, size), clip);
        }
        self.window.clear();
        let look = FurniLook { class: WINDOW, state: 0, color: 0 };
        self.images.oriented(assets, &boot.gamedata, look, WINDOW_DIRECTION, [0.0, 0.0], &mut self.window);
        if let Some(area) = extent(&self.window) {
            place(&mut self.window, area, window_corner(canvas, (area[3] - area[1]) as i32), clip);
            out.append(&mut self.window);
        }
        room.and(Outcome::when_loaded(is_loaded(assets, WINDOW)))
    }

    pub fn keeps_landscape(&mut self, compositions: &mut Compositions) -> bool {
        self.room.keeps_landscape(compositions)
    }
}

pub fn paint_view(
    room: &mut RoomPreview,
    boot: &Boot,
    images: LandscapeImages,
    white: TexRect,
    canvas: (i32, i32),
    out: &mut Vec<Quad>,
) -> Outcome {
    let look = FurniLook { class: WINDOW, state: 0, color: 0 };
    let window = Subject { look, values: None, direction: VIEW_DIRECTION, placement: Placement::Wall, extra: 0 };
    room.open_wall(WINDOW, WALL_SPOT);
    room.paint_landscape(boot, images, white, canvas, Some(window), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_and_its_window_are_placed_like_the_reference() {
        assert_eq!(room_corner((360, 240), (386, 402)), (-58, -61));
        assert_eq!(window_corner((360, 240), 100), (139, 70));
    }

    #[test]
    fn slanted_planes_count_with_all_their_corners() {
        let mut quad = Quad::sprite(TexRect { w: 10, h: 10, ..TexRect::default() }, 0.0, 0.0, false);
        (quad.axis_x, quad.axis_y) = ([32.0, 16.0], [-32.0, 16.0]);
        assert_eq!(room_extent(&[quad]), Some([-32.0, 0.0, 32.0, 32.0]));
        assert_eq!(room_extent(&[]), None);
    }
}
