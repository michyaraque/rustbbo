pub mod bitmap;
pub mod library;
pub mod picker;
pub mod sections;
pub mod store;

pub use library::{ImageKey, Library, Source, Variant};
pub use sections::{Entry, Section, SectionKind, Sections};
pub use store::Store;

pub const ENABLED: &str = "habbicons.enabled";
pub const OPEN_LINK: &str = "habbicons/open";
pub const LINK_PREFIX: &str = "habbicons/";

#[derive(Default)]
pub struct Habbicons {
    pub enabled: bool,
    pub store: Store,
    pub library: Library,
}

pub fn placed_quad(tex: render::TexRect, node: &ui::layout::Node) -> render::Quad {
    let area = ui::skin::Rect::new(0, 0, node.rect.w, node.rect.h);
    match ui::bitmap::BitmapFit::from_node(node).place((tex.w as u32, tex.h as u32), area) {
        Some(p) => render::Quad::sprite(tex, p.x, p.y, p.mirror[0]).scaled(p.w, p.h),
        None => render::Quad::sprite(tex, 0.0, 0.0, false),
    }
}

pub fn solid_quad(white: render::TexRect, w: i32, h: i32, rgb: u32) -> render::Quad {
    render::Quad::sprite(white, 0.0, 0.0, false).scaled(w as f32, h as f32).tint(rgb, 255)
}
