use rustbbo_assets::furni::Ink;
use rustbbo_render::{Blend, DrawList, Quad, TexRect};
use rustbbo_room::furni::Layer;
use rustbbo_room::scene::PlaneShape;

pub fn multiply(a: u32, b: u32) -> u32 {
    let ch = |s: u32| (((a >> s) & 255) * ((b >> s) & 255) / 255) << s;
    ch(16) | ch(8) | ch(0)
}

#[derive(Debug, Clone, Copy)]
pub struct PlaneFill {
    pub tex: TexRect,
    pub color: u32,
    pub repeat: [f32; 2],
    pub offset: [f32; 2],
}

#[derive(Default)]
pub struct Painter {
    items: Vec<(f64, Quad)>,
}

impl Painter {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn plane(&mut self, shape: &PlaneShape, center: [f32; 2], fill: PlaneFill) {
        let quad = Quad {
            origin: [shape.origin[0] + center[0], shape.origin[1] + center[1]],
            axis_x: shape.axis_u,
            axis_y: shape.axis_v,
            tex: fill.tex,
            repeat: fill.repeat,
            offset: fill.offset,
            color: [0; 4],
            blend: Blend::Normal,
        }
        .tint(fill.color, 255);
        self.items.push((shape.sort, quad));
    }

    pub fn layers(&mut self, sheet: TexRect, at: [f32; 2], depth: f64, layers: &[Layer]) {
        for l in layers {
            let Some(tex) = sheet.sub(l.frame.x, l.frame.y, l.frame.w, l.frame.h) else {
                continue;
            };
            let blend = if l.ink == Ink::Add { Blend::Add } else { Blend::Normal };
            let color = if blend == Blend::Add { 0xFFFFFF } else { l.color };
            let quad = Quad::sprite(tex, at[0] + l.x as f32, at[1] + l.y as f32, l.frame.flip_h).tint(color, l.alpha).blend(blend);
            self.items.push((depth + l.relative_depth, quad));
        }
    }

    pub fn push(&mut self, sort: f64, quad: Quad) {
        self.items.push((sort, quad));
    }

    pub fn finish(&mut self, list: &mut DrawList) {
        self.items.sort_by(|a, b| b.0.total_cmp(&a.0));
        list.quads.extend(self.items.drain(..).map(|(_, q)| q));
    }
}
