use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter, TexRect};
use room::materials::PlaneLayer;
use room::planes::PlaneKind;
use room::scene::PlaneShape;

use super::RoomView;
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
    pub content: &'a ClientContent,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub white: TexRect,
    pub center: [f32; 2],
}

impl PlanePainter<'_> {
    pub fn paint(&mut self, scratch: &mut Vec<PlaneLayer>) {
        let view = self.view;
        self.shapes(view.shapes(), None, scratch);
        if let Some((kind, shapes)) = view.highlight() {
            self.shapes(shapes, Some(highlight_filter(kind)), scratch);
        }
    }

    fn shapes(&mut self, shapes: &[PlaneShape], filter: Option<&Filter>, scratch: &mut Vec<PlaneLayer>) {
        let scale = self.view.geometry.scale();
        let unit = (scale / 2.0) as f32;
        for shape in shapes {
            let type_id = match shape.kind {
                PlaneKind::Floor => self.view.floor_type.as_str(),
                _ => self.view.wall_type.as_str(),
            };
            let normal = self.view.geometry.coordinate_position(shape.normal.normalize_or_zero());
            self.content.materials.layers(shape.kind, type_id, scale as u16, normal, scratch);
            let textured = shape.left_len >= 1.0 && shape.right_len >= 1.0;
            if scratch.is_empty() {
                self.solid(shape, shape.color, filter);
            }
            for layer in scratch.iter() {
                let color = multiply(layer.color, shape.color);
                let tex = layer
                    .asset
                    .as_deref()
                    .filter(|_| textured)
                    .and_then(|a| self.assets.image(a, || self.content.room.url(a)))
                    .filter(|t| t.w > 0 && t.h > 0);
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
        let (w, h) = (shape.left_len as f32 * unit, shape.right_len as f32 * unit);
        let offset = match shape.kind {
            PlaneKind::Floor => [-(shape.floor_offset[0] as f32) * unit / tw, -(shape.floor_offset[1] as f32) * unit / th],
            _ => [0.0, layer_offset as f32 / th],
        };
        PlaneFill { tex, color, repeat: [w / tw, h / th], offset }
    }

    fn emit(&mut self, shape: &PlaneShape, fill: PlaneFill, filter: Option<&Filter>) {
        let tiles = fill.repeat;
        let hole = if shape.kind == PlaneKind::Wall { self.view.door_hole(shape.index) } else { None };
        let Some([x0, y0, x1, y1]) = hole else {
            self.painter.plane(shape, self.center, fill, filter);
            return;
        };
        let parts = [[0.0, 0.0, x0, 1.0], [x1, 0.0, 1.0, 1.0], [x0, 0.0, x1, y0], [x0, y1, x1, 1.0]];
        for [u0, v0, u1, v1] in parts {
            if u1 - u0 <= 0.0 || v1 - v0 <= 0.0 {
                continue;
            }
            let part = shape.part(u0, v0, u1, v1);
            let fill = PlaneFill {
                repeat: [tiles[0] * (u1 - u0), tiles[1] * (v1 - v0)],
                offset: [fill.offset[0] + tiles[0] * u0, fill.offset[1] + tiles[1] * v0],
                ..fill
            };
            self.painter.plane(&part, self.center, fill, filter);
        }
    }
}
