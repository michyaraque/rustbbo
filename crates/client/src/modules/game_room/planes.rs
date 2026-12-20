use render::TexRect;
use room::materials::PlaneLayer;
use room::planes::PlaneKind;
use room::scene::PlaneShape;

use super::RoomView;
use crate::content::ClientContent;
use crate::engine::assets::AssetStore;
use crate::scene::painter::{Painter, PlaneFill, multiply};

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
        let scale = self.view.geometry.scale();
        let unit = (scale / 2.0) as f32;
        for shape in self.view.shapes() {
            let type_id = match shape.kind {
                PlaneKind::Floor => self.view.floor_type.as_str(),
                _ => self.view.wall_type.as_str(),
            };
            let normal = self.view.geometry.coordinate_position(shape.normal.normalize_or_zero());
            self.content.materials.layers(shape.kind, type_id, scale as u16, normal, scratch);
            let textured = shape.left_len >= 1.0 && shape.right_len >= 1.0;
            if scratch.is_empty() {
                self.solid(shape, shape.color);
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
                    Some(tex) => self.textured(shape, tex, color, unit, layer.offset),
                    None => self.solid(shape, color),
                }
            }
        }
    }

    fn solid(&mut self, shape: &PlaneShape, color: u32) {
        let fill = PlaneFill { tex: self.white, color, repeat: [1.0, 1.0], offset: [0.0, 0.0] };
        self.emit(shape, fill, [1.0, 1.0]);
    }

    fn textured(&mut self, shape: &PlaneShape, tex: TexRect, color: u32, unit: f32, layer_offset: i32) {
        let (tw, th) = (tex.w as f32, tex.h as f32);
        let (w, h) = (shape.left_len as f32 * unit, shape.right_len as f32 * unit);
        let offset = match shape.kind {
            PlaneKind::Floor => [-(shape.floor_offset[0] as f32) * unit / tw, -(shape.floor_offset[1] as f32) * unit / th],
            _ => [0.0, layer_offset as f32 / th],
        };
        let repeat = [w / tw, h / th];
        self.emit(shape, PlaneFill { tex, color, repeat, offset }, repeat);
    }

    fn emit(&mut self, shape: &PlaneShape, fill: PlaneFill, tiles: [f32; 2]) {
        let Some([x0, y0, x1, y1]) = self.view.door_hole(shape.index) else {
            self.painter.plane(shape, self.center, fill);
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
            self.painter.plane(&part, self.center, fill);
        }
    }
}
