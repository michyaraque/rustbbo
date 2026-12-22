use render::{ComposeKind, Quad, TexRect};
use room::furni::Layer;

use crate::engine::compose::{CompositeKey, Compositions, Purpose};
use crate::imaging::image_box;
use crate::scene::painter::Painter;
use crate::wired::effects::EffectTarget;

pub const SCALE: i32 = 64;
const HALF: f32 = 2.0;

#[derive(Default)]
pub struct Halved {
    full: Painter,
    quads: Vec<Quad>,
}

impl Halved {
    #[expect(clippy::too_many_arguments, reason = "mirrors Painter::layers with the composition it draws through")]
    pub fn draw(
        &mut self,
        painter: &mut Painter,
        compositions: &mut Compositions,
        id: i32,
        sheet: TexRect,
        at: [f32; 2],
        depth: f64,
        layers: &[Layer],
    ) {
        self.full.clear();
        self.full.layers(sheet, [0.0; 2], 0.0, layers, None);
        self.quads.clear();
        let mut items: Vec<&(f64, Quad)> = self.full.items().iter().collect();
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.quads.extend(items.into_iter().map(|(_, quad)| *quad));
        let Some([left, top, right, bottom]) = image_box::extent(&self.quads) else { return };
        let origin = [(left / HALF).floor(), (top / HALF).floor()];
        let size = ((right / HALF).ceil() - origin[0], (bottom / HALF).ceil() - origin[1]);
        for quad in &mut self.quads {
            *quad = quad.translated(-origin[0] * HALF, -origin[1] * HALF);
        }
        let key = CompositeKey { target: EffectTarget::Floor(id), purpose: Purpose::Image };
        let image = compositions.request(key, (size.0 as u32, size.1 as u32), ComposeKind::Half, &self.quads);
        painter.push(depth, Quad::sprite(image, at[0] + origin[0], at[1] + origin[1], false));
    }
}
