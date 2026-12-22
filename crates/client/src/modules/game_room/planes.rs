use std::hash::{Hash, Hasher};
use std::sync::Arc;

use ahash::AHasher;
use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter, TexRect};
use room::materials::PlaneLayer;
use room::planes::PlaneKind;
use room::scene::PlaneShape;

use super::RoomView;
use super::openings::Openings;
use crate::content::ClientContent;
use crate::engine::assets::AssetStore;
use crate::scene::area_selection::Highlight;
use crate::scene::painter::{Painter, PlaneFill, multiply};

const BRIGHTEN: Filter = matrix([1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 20.0, 0.0, 0.0, 1.5, 0.0, 20.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
const BLUE: Filter = matrix([1.05, 0.0, 0.0, 0.0, 0.0, 0.0, 1.3, 0.0, 0.0, 8.0, 0.0, 0.0, 1.8, 0.0, 20.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
const DARKEN: Filter = matrix([0.55, 0.0, 0.0, 0.0, -10.0, 0.0, 0.55, 0.0, 0.0, -10.0, 0.0, 0.0, 0.55, 0.0, -10.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

const fn matrix(values: [f32; 20]) -> Filter {
    Filter { before: Some(ColorMatrix(values)), glow: None, after: [None; MAX_AFTER] }
}

fn highlight_filter(kind: Highlight) -> &'static Filter {
    match kind {
        Highlight::Brighten => &BRIGHTEN,
        Highlight::Blue => &BLUE,
        Highlight::Darken => &DARKEN,
    }
}

pub struct PlanePainter<'a> {
    pub view: &'a RoomView,
    pub openings: Option<&'a Openings>,
    pub content: &'a ClientContent,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub white: TexRect,
    pub center: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
struct CachedLayer {
    shape: usize,
    color: u32,
    offset: i32,
    texture: Option<usize>,
}

#[derive(Default)]
pub struct PlaneCache {
    built: Option<u64>,
    layers: Vec<CachedLayer>,
    textures: Vec<Arc<str>>,
    shown: Vec<Option<TexRect>>,
    scratch: Vec<PlaneLayer>,
}

fn fingerprint(view: &RoomView) -> u64 {
    let mut hasher = AHasher::default();
    (view.room_id, view.revision(), &view.floor_type, &view.wall_type).hash(&mut hasher);
    hasher.finish()
}

impl PlaneCache {
    pub fn is_loaded(&self) -> bool {
        self.shown.iter().all(Option::is_some)
    }

    fn rebuild(&mut self, view: &RoomView, content: &ClientContent) {
        let fingerprint = fingerprint(view);
        if self.built.replace(fingerprint) == Some(fingerprint) {
            return;
        }
        self.layers.clear();
        self.textures.clear();
        for (index, shape) in view.shapes().iter().enumerate() {
            resolve(view, content, shape, &mut self.scratch);
            if self.scratch.is_empty() {
                self.layers.push(CachedLayer { shape: index, color: shape.color, offset: 0, texture: None });
            }
            let textured = is_textured(shape);
            for layer in self.scratch.drain(..) {
                let texture = layer.asset.filter(|_| textured).map(|asset| {
                    self.textures.iter().position(|known| *known == asset).unwrap_or_else(|| {
                        self.textures.push(asset);
                        self.textures.len() - 1
                    })
                });
                self.layers.push(CachedLayer { shape: index, color: multiply(layer.color, shape.color), offset: layer.offset, texture });
            }
        }
    }
}

fn is_textured(shape: &PlaneShape) -> bool {
    shape.left_len >= 1.0 && shape.right_len >= 1.0
}

fn resolve(view: &RoomView, content: &ClientContent, shape: &PlaneShape, out: &mut Vec<PlaneLayer>) {
    let type_id = if shape.kind == PlaneKind::Floor { &view.floor_type } else { &view.wall_type };
    let normal = view.geometry.coordinate_position(shape.normal.normalize_or_zero());
    content.materials.layers(shape.kind, type_id, view.geometry.scale() as u16, normal, out);
}

impl PlanePainter<'_> {
    pub fn paint(&mut self, cache: &mut PlaneCache) {
        let view = self.view;
        cache.rebuild(view, self.content);
        cache.shown.clear();
        for texture in &cache.textures {
            cache.shown.push(self.texture(texture));
        }
        let unit = (view.geometry.scale() / 2.0) as f32;
        for layer in &cache.layers {
            let shape = &view.shapes()[layer.shape];
            match layer.texture.and_then(|texture| cache.shown[texture]) {
                Some(tex) => self.emit(shape, Self::tiling(shape, tex, layer.color, unit, layer.offset), None),
                None => self.solid(shape, layer.color, None),
            }
        }
        if let Some((kind, shapes)) = view.highlight() {
            self.shapes(shapes, Some(highlight_filter(kind)), &mut cache.scratch);
        }
    }

    fn texture(&mut self, asset: &str) -> Option<TexRect> {
        self.assets.image(asset, || self.content.room.url(asset)).filter(|t| t.w > 0 && t.h > 0)
    }

    fn shapes(&mut self, shapes: &[PlaneShape], filter: Option<&Filter>, scratch: &mut Vec<PlaneLayer>) {
        let scale = self.view.geometry.scale();
        let unit = (scale / 2.0) as f32;
        for shape in shapes {
            resolve(self.view, self.content, shape, scratch);
            let textured = is_textured(shape);
            if scratch.is_empty() {
                self.solid(shape, shape.color, filter);
            }
            for layer in scratch.iter() {
                let color = multiply(layer.color, shape.color);
                let tex = layer.asset.as_deref().filter(|_| textured).and_then(|asset| self.texture(asset));
                match tex {
                    Some(tex) => self.emit(shape, Self::tiling(shape, tex, color, unit, layer.offset), filter),
                    None => self.solid(shape, color, filter),
                }
            }
        }
    }

    fn solid(&mut self, shape: &PlaneShape, color: u32, filter: Option<&Filter>) {
        let fill = PlaneFill { tex: self.white, color, repeat: [1.0, 1.0], offset: [0.0, 0.0] };
        self.emit(shape, fill, filter);
    }

    fn tiling(shape: &PlaneShape, tex: TexRect, color: u32, unit: f32, layer_offset: i32) -> PlaneFill {
        let (tw, th) = (tex.w as f32, tex.h as f32);
        let (w, h) = ((shape.left_len as f32 * unit).round(), (shape.right_len as f32 * unit).round());
        let offset = match shape.kind {
            PlaneKind::Floor => [-(shape.floor_offset[0] as f32) * unit / tw, -(shape.floor_offset[1] as f32) * unit / th],
            _ => [0.0, layer_offset as f32 / th],
        };
        PlaneFill { tex, color, repeat: [w / tw, h / th], offset }
    }

    fn emit(&mut self, shape: &PlaneShape, fill: PlaneFill, filter: Option<&Filter>) {
        if shape.kind != PlaneKind::Wall {
            self.painter.plane(shape, self.center, fill, filter);
            return;
        }
        let mut left = 0.0;
        for [x0, y0, x1, y1] in self.openings.into_iter().flat_map(|openings| openings.holes(shape.index)) {
            self.around(shape, fill, filter, left, [x0, y0, x1, y1]);
            left = x1;
        }
        if left == 0.0
            && let Some(door) = self.view.door_hole(shape.index)
        {
            self.around(shape, fill, filter, left, door);
            left = door[2];
        }
        if left == 0.0 {
            self.painter.plane(shape, self.center, fill, filter);
        } else {
            self.piece(shape, fill, filter, [left, 0.0, 1.0, 1.0]);
        }
    }

    fn around(&mut self, shape: &PlaneShape, fill: PlaneFill, filter: Option<&Filter>, left: f32, [x0, y0, x1, y1]: [f32; 4]) {
        for part in [[left, 0.0, x0, 1.0], [x0, 0.0, x1, y0], [x0, y1, x1, 1.0]] {
            self.piece(shape, fill, filter, part);
        }
    }

    fn piece(&mut self, shape: &PlaneShape, fill: PlaneFill, filter: Option<&Filter>, [u0, v0, u1, v1]: [f32; 4]) {
        if u1 - u0 <= 0.0 || v1 - v0 <= 0.0 {
            return;
        }
        let tiles = fill.repeat;
        let fill = PlaneFill {
            repeat: [tiles[0] * (u1 - u0), tiles[1] * (v1 - v0)],
            offset: [fill.offset[0] + tiles[0] * u0, fill.offset[1] + tiles[1] * v0],
            ..fill
        };
        self.painter.plane(&shape.part(u0, v0, u1, v1), self.center, fill, filter);
    }
}
