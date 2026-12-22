use assets::furni::Ink;
use render::{Blend, DrawList, Filter, Quad, SceneFilter, TexRect};

use crate::engine::pick::{Hit, Target};
use room::furni::{Layer, SpriteTag};
use room::planes::PlaneKind;
use room::scene::PlaneShape;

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

#[derive(Debug, Clone, Copy)]
pub struct RoomColors {
    pub planes: u32,
    pub sprites: u32,
    pub background: u32,
    pub backdrop: Option<Quad>,
    pub colorizer: Option<Quad>,
}

impl Default for RoomColors {
    fn default() -> Self {
        Self { planes: WHITE, sprites: WHITE, background: 0, backdrop: None, colorizer: None }
    }
}

const WHITE: u32 = 0xFFFFFF;

#[derive(Default)]
pub struct Painter {
    items: Vec<(f64, Quad)>,
    lights: Vec<u8>,
    light: u8,
    scene: SceneFilter,
    order: Vec<(f64, u32)>,
    hits: Vec<(f64, Hit)>,
    colors: RoomColors,
    filters: Vec<Filter>,
}

impl Painter {
    pub fn clear(&mut self) {
        self.items.clear();
        self.lights.clear();
        self.light = 0;
        self.scene = SceneFilter::default();
        self.hits.clear();
        self.filters.clear();
        self.colors = RoomColors::default();
    }

    pub fn set_colors(&mut self, colors: RoomColors) {
        self.colors = colors;
    }

    pub fn set_scene(&mut self, scene: SceneFilter) {
        self.scene = scene;
    }

    pub fn set_light(&mut self, light: u8) {
        self.light = light;
    }

    fn add(&mut self, sort: f64, quad: Quad) {
        self.items.push((sort, quad));
        self.lights.push(self.light);
    }

    pub fn colors(&self) -> &RoomColors {
        &self.colors
    }

    pub fn items(&self) -> &[(f64, Quad)] {
        &self.items
    }

    pub fn hit(&mut self, sort: f64, target: Target, quad: &Quad) {
        self.tagged_hit(sort, target, quad, SpriteTag::Plain);
    }

    pub fn tagged_hit(&mut self, sort: f64, target: Target, quad: &Quad, tag: SpriteTag) {
        let mirrored = quad.repeat[0] < 0.0;
        let side = |drawn: f32, texels: u16| if drawn == 0.0 { f32::from(texels) } else { drawn.abs() };
        let size = [side(quad.axis_x[0], quad.tex.w), side(quad.axis_y[1], quad.tex.h)];
        self.hits.push((sort, Hit { target, x: quad.origin[0], y: quad.origin[1], size, tex: quad.tex, mirrored, tag }));
    }

    pub fn take_hits(&mut self, out: &mut Vec<Hit>) {
        self.order.clear();
        self.order.extend(self.hits.iter().enumerate().map(|(i, (sort, _))| (*sort, i as u32)));
        self.order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out.clear();
        out.extend(self.order.iter().map(|&(_, i)| self.hits[i as usize].1));
        self.hits.clear();
    }

    pub fn plane(&mut self, shape: &PlaneShape, center: [f32; 2], fill: PlaneFill, filter: Option<&Filter>) {
        let filter = filter.map(|f| render::intern(&mut self.filters, f));
        let quad = Quad {
            origin: [shape.origin[0] + center[0], shape.origin[1] + center[1]],
            axis_x: shape.axis_u,
            axis_y: shape.axis_v,
            tex: fill.tex,
            repeat: fill.repeat,
            offset: fill.offset,
            color: [0; 4],
            add: [0; 3],
            clip: render::Clip::None,
            greyscale: false,
            blend: Blend::Normal,
            filter,
            opacity: 1.0,
        }
        .tint(if shape.kind == PlaneKind::Landscape { fill.color } else { multiply(fill.color, self.colors.planes) }, 255);
        self.add(shape.sort, quad);
    }

    pub fn layers(&mut self, sheet: TexRect, at: [f32; 2], depth: f64, layers: &[Layer], target: Option<Target>) {
        self.draw_layers(sheet, None, at, depth, layers, target, None);
    }

    pub fn layers_with_image(
        &mut self,
        sheet: TexRect,
        image: Option<TexRect>,
        at: [f32; 2],
        depth: f64,
        layers: &[Layer],
        target: Option<Target>,
    ) {
        self.draw_layers(sheet, image, at, depth, layers, target, None);
    }

    pub fn filtered_layers(
        &mut self,
        sheet: TexRect,
        at: [f32; 2],
        depth: f64,
        layers: &[Layer],
        target: Option<Target>,
        filter: Option<&Filter>,
    ) {
        self.draw_layers(sheet, None, at, depth, layers, target, filter);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_layers(
        &mut self,
        sheet: TexRect,
        image: Option<TexRect>,
        at: [f32; 2],
        depth: f64,
        layers: &[Layer],
        target: Option<Target>,
        filter: Option<&Filter>,
    ) {
        let filter = filter.map(|f| render::intern(&mut self.filters, f));
        for l in layers {
            let source = if l.external { image } else { Some(sheet) };
            let Some(tex) = source.and_then(|s| s.sub(l.frame.x, l.frame.y, l.frame.w, l.frame.h)) else {
                continue;
            };
            let blend = if l.ink == Ink::Add { Blend::Add } else { Blend::Normal };
            let color = if blend == Blend::Add { 0xFFFFFF } else { l.color };
            let filter = if blend == Blend::Add { None } else { filter };
            let quad =
                Quad::sprite(tex, at[0] + l.x as f32, at[1] + l.y as f32, l.frame.flip_h).tint(color, l.alpha).blend(blend).filter(filter);
            if let (Some(t), false) = (target, l.ignore_mouse) {
                self.tagged_hit(depth + l.relative_depth, t, &quad, l.tag);
            }
            self.add(depth + l.relative_depth, quad);
        }
    }

    pub fn push(&mut self, sort: f64, quad: Quad) {
        self.add(sort, quad);
    }

    pub fn push_filtered(&mut self, sort: f64, quad: Quad, filter: Option<&Filter>) {
        let filter = filter.map(|f| render::intern(&mut self.filters, f));
        self.add(sort, quad.filter(filter));
    }

    pub fn finish(&mut self, list: &mut DrawList, pivot: [f32; 2], scale: f32) {
        self.order.clear();
        self.order.extend(self.items.iter().enumerate().map(|(i, (sort, _))| (*sort, i as u32)));
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let tint = self.colors.sprites;
        list.quads.extend(self.colors.backdrop);
        let proxied = scale.abs() < 1.0 && self.items.iter().all(|(_, q)| q.blend == Blend::Normal);
        let z = if proxied { scale.signum() } else { scale };
        let start = list.quads.len();
        let items = &self.items;
        list.extend_from(&self.filters, self.order.iter().map(|&(_, i)| items[i as usize].1).map(|mut q| {
            if z != 1.0 {
                q.origin = [pivot[0] + (q.origin[0] - pivot[0]) * z, pivot[1] + (q.origin[1] - pivot[1]) * z];
                q.axis_x = [q.axis_x[0] * z, q.axis_x[1] * z];
                q.axis_y = [q.axis_y[0] * z, q.axis_y[1] * z];
            }
            if tint != WHITE && q.blend != Blend::Add {
                let [r, g, b, a] = q.color;
                let rgb = multiply(((r as u32) << 16) | ((g as u32) << 8) | b as u32, tint);
                q.color = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, a];
            }
            q
        }));
        if self.scene.is_active() {
            list.scene.quads = start..list.quads.len();
            list.scene.filter = self.scene;
            list.scene.lights.clear();
            if self.lights.iter().any(|&light| light > 0) {
                list.scene.lights.extend(self.order.iter().map(|&(_, i)| self.lights[i as usize]));
            }
        }
        self.items.clear();
        self.lights.clear();
        if proxied {
            list.proxy = Some(render::ZoomProxy { quads: start..list.quads.len(), pivot, scale: scale.abs() });
        }
        list.quads.extend(self.colors.colorizer);
    }
}

pub fn nine_slice(out: &mut DrawList, tex: TexRect, cut: [u16; 4], rect: [f32; 4], color: u32, blend: Blend) {
    let [cx, cy, cw, ch] = cut.map(|v| v as f32);
    let (tw, th) = (tex.w as f32, tex.h as f32);
    let (right, bottom) = (tw - cx - cw, th - cy - ch);
    let [x, y, w, h] = rect;
    let (mw, mh) = ((w - cx - right).max(0.0), (h - cy - bottom).max(0.0));
    let cols = [(0.0, cx, x, cx), (cx, cw, x + cx, mw), (cx + cw, right, x + cx + mw, right)];
    let rows = [(0.0, cy, y, cy), (cy, ch, y + cy, mh), (cy + ch, bottom, y + cy + mh, bottom)];
    for (sy, sh, dy, dh) in rows {
        for (sx, sw, dx, dw) in cols {
            if sw <= 0.0 || sh <= 0.0 || dw <= 0.0 || dh <= 0.0 {
                continue;
            }
            let Some(sub) = tex.sub(sx as u16, sy as u16, sw as u16, sh as u16) else { continue };
            out.push(Quad::sprite(sub, dx, dy, false).scaled(dw, dh).tint(color, 255).blend(blend));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x: f32) -> Quad {
        Quad::sprite(TexRect { page: 0, x: 0, y: 0, w: 1, h: 1 }, x, 0.0, false)
    }

    #[test]
    fn a_negative_scale_turns_every_sprite_around_the_pivot() {
        let mut painter = Painter::default();
        painter.push(1.0, quad(12.0));
        let mut list = DrawList::default();
        painter.finish(&mut list, [10.0, 0.0], -2.0);
        assert_eq!((list.quads[0].origin, list.quads[0].axis_x, list.quads[0].axis_y), ([6.0, 0.0], [-2.0, 0.0], [0.0, -2.0]));
        painter.push(1.0, quad(12.0));
        painter.finish(&mut list, [10.0, 0.0], -0.5);
        assert_eq!((list.quads[1].origin[0], list.proxy.as_ref().map(|proxy| proxy.scale)), (8.0, Some(0.5)));
    }

    #[test]
    fn far_sprites_draw_first_and_ties_keep_their_push_order() {
        let mut painter = Painter::default();
        for (sort, x) in [(1.0, 0.0), (5.0, 1.0), (1.0, 2.0), (5.0, 3.0), (3.0, 4.0)] {
            painter.push(sort, quad(x));
        }
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0);
        let order: Vec<f32> = list.quads.iter().map(|q| q.origin[0]).collect();
        assert_eq!(order, vec![1.0, 3.0, 4.0, 0.0, 2.0]);
        let mut again = DrawList::default();
        painter.finish(&mut again, [0.0, 0.0], 1.0);
        assert!(again.quads.is_empty());
    }

    #[test]
    fn lights_follow_their_sprites_through_the_sort() {
        let mut painter = Painter::default();
        painter.push(1.0, quad(0.0));
        painter.set_light(200);
        painter.push(5.0, quad(1.0));
        painter.set_light(0);
        painter.push(3.0, quad(2.0));
        painter.set_scene(SceneFilter { blur: 2.0, darkness: None });
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0);
        assert_eq!((list.scene.quads.clone(), list.scene.lights.clone()), (0..3, vec![200, 0, 0]));
    }
}
