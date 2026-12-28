use render::{Quad, TexRect};

use super::colors::HeightColors;
use super::heightmap::{TileImage, View};
use super::preview::{Preview, TILE_ASSETS};

pub(super) const TILE_BASE: [&str; 2] = ["floor_editor_tile_base_png", "floor_editor_tile_base_large_png"];
pub(super) const TILE_ENTRY: [&str; 2] = ["floor_editor_tile_entry_png", "floor_editor_tile_entry_large_png"];
const HEIGHTMAP_BACKGROUND: u32 = 0x000000;
const PREVIEW_BACKGROUND: u32 = 0xFFFFFF;

fn fill(white: TexRect, w: i32, h: i32, color: u32) -> Quad {
    Quad::sprite(white, 0.0, 0.0, false).scaled(w as f32, h as f32).tint(color, 255)
}

pub fn heightmap(
    view: &View,
    zoom: i32,
    colors: &HeightColors,
    white: TexRect,
    mut tex: impl FnMut(&str) -> Option<TexRect>,
    out: &mut Vec<Quad>,
) -> bool {
    out.clear();
    let large = usize::from(zoom != 1);
    let (Some(base), Some(entry)) = (tex(TILE_BASE[large]), tex(TILE_ENTRY[large])) else { return false };
    if view.width <= 0 || view.height <= 0 {
        return true;
    }
    out.push(fill(white, view.width, view.height, HEIGHTMAP_BACKGROUND));
    for t in &view.tiles {
        let quad = match t.image {
            TileImage::Entry => Quad::sprite(entry, t.x as f32, t.y as f32, false),
            TileImage::Height { level, occupied } => {
                Quad::sprite(base, t.x as f32, t.y as f32, false).tint(colors.tile_tint(level, occupied), 255)
            }
        };
        out.push(quad);
    }
    true
}

pub fn preview(preview: &Preview, white: TexRect, mut tex: impl FnMut(&str) -> Option<TexRect>, out: &mut Vec<Quad>) -> bool {
    out.clear();
    let mut tiles = [None; TILE_ASSETS.len()];
    let mut ready = true;
    for (slot, name) in tiles.iter_mut().zip(TILE_ASSETS) {
        *slot = tex(name);
        ready &= slot.is_some();
    }
    if !ready {
        return false;
    }
    if preview.width <= 0 || preview.height <= 0 {
        return true;
    }
    out.push(fill(white, preview.width, preview.height, PREVIEW_BACKGROUND));
    for t in &preview.tiles {
        if let Some(image) = tiles.get(t.kind as usize).copied().flatten() {
            out.push(Quad::sprite(image, t.x as f32, t.y as f32, false));
        }
    }
    true
}

pub fn colormap(colors: &HeightColors, white: TexRect, size: (i32, i32), out: &mut Vec<Quad>) {
    out.clear();
    let (width, height) = size;
    let mut start = 0;
    while start < width {
        let level = colors.bar_level(start, width);
        let mut end = start + 1;
        while end < width && colors.bar_level(end, width) == level {
            end += 1;
        }
        out.push(
            Quad::sprite(white, start as f32, 0.0, false).scaled((end - start) as f32, height as f32).tint(colors.bar_color(level), 255),
        );
        start = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colormap_draws_one_band_per_level() {
        let mut out = Vec::new();
        colormap(&HeightColors::default(), TexRect::default(), (315, 19), &mut out);
        assert_eq!(out.len(), 30);
        assert_eq!(out[0].origin, [0.0, 0.0]);
        assert_eq!(out[1].origin, [11.0, 0.0]);
    }
}
