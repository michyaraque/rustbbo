use glam::DVec3;
use oc_assets::image::decode_png_premultiplied;
use oc_assets::library::Library;
use oc_client::view::Painter;
use oc_render::DrawList;
use oc_room::furni::{FurniState, Visualizer};
use oc_room::geometry::RoomGeometry;
use oc_room::heightmap::FloorMap;
use oc_room::scene::{object_depth, plane_shapes};

const MODEL: &str = "xxxxxxxxxxxx\rxxxx00000000\rxxxx00000000\rxxxx00000000\rxxxx00000000\rxxx000000000\rxxxx00000000\rxxxx00000000\rxxxx00000000\rxxxx11110000\rxxxx22220000\rxxxx22220000\rxxxxxxxxxxxx\r";

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("output png");
    let furni = args.next();
    let (w, h) = (900u32, 640u32);
    let mut renderer = oc_render::headless().expect("gpu");
    renderer.clear_color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    let map = FloorMap::parse(MODEL, false, -1);
    let planes = map.planes(1.0, 1.0);
    let mut geometry = RoomGeometry::new(64.0);
    geometry.set_location(DVec3::new(8.0, 7.0, 0.0));
    let center = [(w / 2) as f32, (h / 2) as f32];
    let mut painter = Painter::default();
    for shape in plane_shapes(&geometry, &planes.planes) {
        painter.plane(renderer.white(), &shape, center);
    }
    if let Some(path) = furni {
        let lib = Library::from_hab(std::fs::read(path).unwrap().into()).unwrap();
        let img = decode_png_premultiplied(lib.sheet.as_deref().unwrap()).unwrap();
        let region = renderer.upload(img.width, img.height, &img.pixels).unwrap();
        let mut vis = Visualizer::default();
        let mut layers = Vec::new();
        for (x, y, z, dir, color) in [(6.0, 4.0, 0.0, 2, 0u16), (7.0, 4.0, 0.0, 4, 2), (6.0, 5.0, 0.0, 0, 5), (7.0, 10.0, 2.0, 6, 7), (5.0, 9.0, 1.0, 2, 9)] {
            let state = FurniState::new(dir * 45, 0, color);
            layers.clear();
            vis.layers(&lib.name, &lib, 64, &state, &mut layers);
            let (sx, sy, depth) = object_depth(&geometry, DVec3::new(x, y, z), false).unwrap();
            painter.layers(region.rect, [sx as f32 + center[0], sy as f32 + center[1]], depth, &layers);
        }
    }
    let mut list = DrawList::default();
    painter.finish(&mut list);
    let rgba = renderer.render_to_rgba((w, h), [0.0, 0.0], &list);
    println!("quads={} draw calls={}", list.quads.len(), renderer.last_draw_calls());
    let file = std::fs::File::create(&out).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
}
