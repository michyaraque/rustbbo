use assets::furni::Ink;
use assets::library::AssetFrame;
use render::{Blend, Darkness, DrawList, Filter, Garment, Quad, SceneFilter, Surface, TexRect};

use super::lighting::{self, Lights};
use crate::engine::assets::PlacedPiece;
use crate::engine::pick::{Hit, Hits, Substance, Target};
use room::furni::{Layer, SpriteTag};
use room::planes::PlaneKind;
use room::scene::PlaneShape;

pub fn multiply(a: u32, b: u32) -> u32 {
    let ch = |s: u32| (((a >> s) & 255) * ((b >> s) & 255) / 255) << s;
    ch(16) | ch(8) | ch(0)
}

fn dyed([r, g, b, a]: [u8; 4], dye: u32) -> [u8; 4] {
    let rgb = multiply((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b), dye);
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, a]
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
pub const UNDYED: u32 = WHITE;
const EDGE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Object(Target),
    ScreenOnly,
}

pub struct Painter {
    items: Vec<(f64, Quad)>,
    lights: Vec<u8>,
    light: u8,
    dye: u32,
    dyed_from: usize,
    owner: Option<Owner>,
    owners: Option<Vec<Option<Owner>>>,
    scene: SceneFilter,
    surface: Surface,
    surfaces: Vec<Surface>,
    cast: u16,
    casts: Vec<u16>,
    pub room_lights: Lights,
    order: Vec<(u64, u32)>,
    hits: Hits,
    colors: RoomColors,
    filters: Vec<Filter>,
}

impl Default for Painter {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            lights: Vec::new(),
            light: 0,
            dye: UNDYED,
            dyed_from: 0,
            owner: None,
            owners: None,
            scene: SceneFilter::default(),
            surface: Surface::UNLIT,
            surfaces: Vec::new(),
            cast: 0,
            casts: Vec::new(),
            room_lights: Lights::default(),
            order: Vec::new(),
            hits: Hits::default(),
            colors: RoomColors::default(),
            filters: Vec::new(),
        }
    }
}

impl Painter {
    pub fn clear(&mut self) {
        self.items.clear();
        self.lights.clear();
        self.light = 0;
        (self.dye, self.dyed_from) = (UNDYED, 0);
        self.owner = None;
        self.owners = None;
        self.scene = SceneFilter::default();
        self.surface = Surface::UNLIT;
        self.surfaces.clear();
        self.cast = 0;
        self.casts.clear();
        self.room_lights.clear();
        self.hits.clear();
        self.filters.clear();
        self.colors = RoomColors::default();
    }

    pub fn set_colors(&mut self, colors: RoomColors) {
        self.colors = colors;
    }

    pub fn set_cinema(&mut self, blur: f32, darkness: Option<Darkness>) {
        (self.scene.blur, self.scene.darkness) = (blur, darkness);
    }

    pub fn stand(&mut self, surface: Surface) {
        self.surface = self.room_lights.surface(surface);
        self.cast = 0;
    }

    pub fn cast(&mut self, caster: u16) {
        self.cast = caster;
    }

    pub fn set_light(&mut self, light: u8) {
        self.light = light;
    }

    pub fn set_dye(&mut self, dye: u32) {
        if self.dye != UNDYED {
            for (_, quad) in self.items[self.dyed_from..].iter_mut().filter(|(_, quad)| quad.blend != Blend::Add) {
                quad.color = dyed(quad.color, self.dye);
            }
        }
        (self.dye, self.dyed_from) = (dye, self.items.len());
    }

    pub fn set_owner(&mut self, owner: Option<Owner>) {
        self.owner = owner;
    }

    pub fn record_owners(&mut self) {
        self.owners = Some(vec![None; self.items.len()]);
    }

    pub fn owners(&self) -> Option<&[Option<Owner>]> {
        self.owners.as_deref()
    }

    fn add(&mut self, sort: f64, quad: Quad) {
        self.add_owned(sort, quad, self.owner);
    }

    fn add_owned(&mut self, sort: f64, quad: Quad, owner: Option<Owner>) {
        self.items.push((sort, quad));
        self.lights.push(self.light);
        self.surfaces.push(self.surface);
        self.casts.push(self.cast);
        if let Some(owners) = &mut self.owners {
            owners.push(owner);
        }
    }

    pub fn colors(&self) -> &RoomColors {
        &self.colors
    }

    pub fn items(&self) -> &[(f64, Quad)] {
        &self.items
    }

    pub fn hit(&mut self, sort: f64, target: Target, quad: &Quad) {
        self.hits.push(sort, hit_of(target, quad, SpriteTag::Plain));
    }

    pub fn hit_only_to_drag(&mut self, sort: f64, target: Target, quad: &Quad) {
        self.hits.push_only_dragged(sort, hit_of(target, quad, SpriteTag::Plain));
    }

    pub fn take_hits(&mut self, out: &mut Hits) {
        std::mem::swap(out, &mut self.hits);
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
            halved: false,
            blend: Blend::Normal,
            filter,
            opacity: 1.0,
            garment: Garment::default(),
        }
        .tint(if shape.kind == PlaneKind::Landscape { fill.color } else { multiply(fill.color, self.colors.planes) }, 255);
        let before = self.surface;
        self.stand(lighting::of_plane(shape));
        self.add_owned(shape.sort, quad, if filter.is_some() { Some(Owner::ScreenOnly) } else { self.owner });
        self.surface = before;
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
        let is_all_glow = layers.iter().all(|layer| layer.ignore_mouse || layer.ink == Ink::Add);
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
                let substance = if blend == Blend::Add && !is_all_glow { Substance::Glow } else { Substance::Solid };
                self.hits.push(depth + l.relative_depth, Hit { substance, ..hit_of(t, &quad, l.tag) });
            }
            self.add_owned(depth + l.relative_depth, quad, target.map(Owner::Object).or(self.owner));
        }
    }

    pub fn draw_pieces(
        &mut self,
        pieces: &[PlacedPiece],
        at: [f32; 2],
        depth: f64,
        layers: &[Layer],
        target: Option<Target>,
        filter: Option<&Filter>,
    ) {
        if pieces.is_empty() {
            return;
        }
        for layer in layers.iter().filter(|layer| layer.external) {
            for piece in pieces {
                let frame = AssetFrame { x: 0, y: 0, w: piece.tex.w, h: piece.tex.h, ..layer.frame };
                let part = Layer { frame, x: layer.x + piece.x, y: layer.y + piece.y, ..*layer };
                self.draw_layers(piece.tex, Some(piece.tex), at, depth, &[part], target, filter);
            }
        }
    }

    pub fn push(&mut self, sort: f64, quad: Quad) {
        self.add(sort, quad);
    }

    pub fn push_undyed(&mut self, sort: f64, quad: Quad) {
        let dye = self.dye;
        self.set_dye(UNDYED);
        self.add(sort, quad);
        self.set_dye(dye);
    }

    pub fn push_owned(&mut self, sort: f64, quad: Quad, owner: Owner) {
        self.add_owned(sort, quad, Some(owner));
    }

    pub fn push_filtered(&mut self, sort: f64, quad: Quad, filter: Option<&Filter>) {
        let filter = filter.map(|f| render::intern(&mut self.filters, f));
        self.add(sort, quad.filter(filter));
    }

    pub fn finish(&mut self, list: &mut DrawList, pivot: [f32; 2], scale: f32, shown: Option<[f32; 2]>) {
        self.set_dye(UNDYED);
        let proxied = scale.abs() < 1.0 && self.items.iter().all(|(_, q)| q.blend == Blend::Normal);
        let z = if proxied { scale.signum() } else { scale };
        let shown = shown.filter(|_| !proxied);
        self.order.clear();
        self.order.extend(
            self.items
                .iter()
                .enumerate()
                .filter(|(_, (_, quad))| shown.is_none_or(|size| quad.filter.is_some() || touches(&zoomed(*quad, pivot, z), size)))
                .map(|(i, (sort, _))| (far_first(*sort), i as u32)),
        );
        self.order.sort_unstable();
        let tint = self.colors.sprites;
        list.quads.extend(self.colors.backdrop);
        let start = list.quads.len();
        let items = &self.items;
        list.extend_from(&self.filters, self.order.iter().map(|&(_, i)| zoomed(items[i as usize].1, pivot, z)).map(|mut q| {
            if tint != WHITE && q.blend != Blend::Add {
                q.color = dyed(q.color, tint);
            }
            q
        }));
        self.room_lights.gather(shown);
        self.scene.lighting = self.room_lights.lighting();
        self.scene.grade = self.room_lights.grade();
        if self.scene.is_active() {
            list.scene.quads = start..list.quads.len();
            list.scene.filter = self.scene;
            list.scene.lights.clear();
            if self.lights.iter().any(|&light| light > 0) {
                list.scene.lights.extend(self.order.iter().map(|&(_, i)| self.lights[i as usize]));
            }
            if self.room_lights.is_on() {
                list.scene.surfaces.extend(self.order.iter().map(|&(_, i)| self.surfaces[i as usize]));
                list.scene.lamps.extend_from_slice(self.room_lights.lamps());
                list.scene.casts.extend(self.order.iter().map(|&(_, i)| self.room_lights.caster_number(self.casts[i as usize])));
                list.scene.casters.extend_from_slice(self.room_lights.casters());
                list.scene.relief = self.room_lights.relief();
            }
        }
        self.items.clear();
        self.lights.clear();
        self.surfaces.clear();
        self.casts.clear();
        if proxied {
            list.proxy = Some(render::ZoomProxy { quads: start..list.quads.len(), pivot, scale: scale.abs() });
        }
        list.quads.extend(self.colors.colorizer);
    }
}

fn hit_of(target: Target, quad: &Quad, tag: SpriteTag) -> Hit {
    let side = |drawn: f32, texels: u16| if drawn == 0.0 { f32::from(texels) } else { drawn.abs() };
    let size = [side(quad.axis_x[0], quad.tex.w), side(quad.axis_y[1], quad.tex.h)];
    Hit { target, x: quad.origin[0], y: quad.origin[1], size, tex: quad.tex, mirrored: quad.repeat[0] < 0.0, tag, substance: Substance::Solid }
}

fn zoomed(mut quad: Quad, pivot: [f32; 2], z: f32) -> Quad {
    if z != 1.0 {
        quad.origin = [pivot[0] + (quad.origin[0] - pivot[0]) * z, pivot[1] + (quad.origin[1] - pivot[1]) * z];
        quad.axis_x = [quad.axis_x[0] * z, quad.axis_x[1] * z];
        quad.axis_y = [quad.axis_y[0] * z, quad.axis_y[1] * z];
    }
    quad
}

pub(super) fn far_first(sort: f64) -> u64 {
    let bits = sort.to_bits();
    let ascending = if bits >> 63 == 0 { bits | 1 << 63 } else { !bits };
    !ascending
}

fn touches(quad: &Quad, size: [f32; 2]) -> bool {
    (0..2).all(|axis| {
        let (origin, across, down) = (quad.origin[axis], quad.axis_x[axis], quad.axis_y[axis]);
        let low = origin + across.min(0.0) + down.min(0.0);
        let high = origin + across.max(0.0) + down.max(0.0);
        high >= -EDGE && low <= size[axis] + EDGE
    })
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
        painter.finish(&mut list, [10.0, 0.0], -2.0, None);
        assert_eq!((list.quads[0].origin, list.quads[0].axis_x, list.quads[0].axis_y), ([6.0, 0.0], [-2.0, 0.0], [0.0, -2.0]));
        painter.push(1.0, quad(12.0));
        painter.finish(&mut list, [10.0, 0.0], -0.5, None);
        assert_eq!((list.quads[1].origin[0], list.proxy.as_ref().map(|proxy| proxy.scale)), (8.0, Some(0.5)));
    }

    #[test]
    fn far_sprites_draw_first_and_ties_keep_their_push_order() {
        let mut painter = Painter::default();
        for (sort, x) in [(1.0, 0.0), (5.0, 1.0), (1.0, 2.0), (5.0, 3.0), (3.0, 4.0)] {
            painter.push(sort, quad(x));
        }
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0, None);
        let order: Vec<f32> = list.quads.iter().map(|q| q.origin[0]).collect();
        assert_eq!(order, vec![1.0, 3.0, 4.0, 0.0, 2.0]);
        let mut again = DrawList::default();
        painter.finish(&mut again, [0.0, 0.0], 1.0, None);
        assert!(again.quads.is_empty());
    }

    #[test]
    fn only_sprites_that_reach_the_screen_are_drawn() {
        let mut painter = Painter::default();
        for x in [-40.0, -1.0, 5.0, 100.0, 140.0] {
            painter.push(1.0, quad(x));
        }
        painter.push(1.0, Quad { axis_x: [-60.0, 0.0], ..quad(150.0) });
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0, Some([100.0, 100.0]));
        assert_eq!(list.quads.iter().map(|q| q.origin[0]).collect::<Vec<_>>(), [-1.0, 5.0, 100.0, 150.0]);
    }

    #[test]
    fn sort_keys_run_from_the_farthest_to_the_nearest() {
        let depths = [f64::INFINITY, 7.5, 1.0, 0.0, -0.0, -0.25, -9.0, f64::NEG_INFINITY];
        assert!(depths.windows(2).all(|pair| far_first(pair[0]) < far_first(pair[1])), "{depths:?}");
    }

    #[test]
    fn owners_are_only_recorded_when_asked_for() {
        let mut painter = Painter::default();
        painter.set_owner(Some(Owner::ScreenOnly));
        painter.push(1.0, quad(0.0));
        assert_eq!(painter.owners(), None);
        painter.clear();
        painter.record_owners();
        painter.push(1.0, quad(0.0));
        painter.set_owner(Some(Owner::Object(Target::Unit(3))));
        painter.push(1.0, quad(1.0));
        painter.push_owned(1.0, quad(2.0), Owner::ScreenOnly);
        assert_eq!(painter.owners(), Some(&[None, Some(Owner::Object(Target::Unit(3))), Some(Owner::ScreenOnly)][..]));
    }

    #[test]
    fn a_dye_colours_what_is_pushed_while_it_is_on() {
        let mut painter = Painter::default();
        painter.push(1.0, quad(0.0));
        painter.set_dye(0xFF0000);
        painter.push(1.0, quad(1.0));
        painter.push_undyed(1.0, quad(2.0));
        painter.push(1.0, quad(3.0).blend(Blend::Add));
        painter.push(1.0, quad(4.0));
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0, None);
        let (white, red) = ([255; 4], [255, 0, 0, 255]);
        assert_eq!(list.quads.iter().map(|quad| quad.color).collect::<Vec<_>>(), [white, red, white, white, red]);
    }

    #[test]
    fn lights_follow_their_sprites_through_the_sort() {
        let mut painter = Painter::default();
        painter.push(1.0, quad(0.0));
        painter.set_light(200);
        painter.push(5.0, quad(1.0));
        painter.set_light(0);
        painter.push(3.0, quad(2.0));
        painter.set_cinema(2.0, None);
        let mut list = DrawList::default();
        painter.finish(&mut list, [0.0, 0.0], 1.0, None);
        assert_eq!((list.scene.quads.clone(), list.scene.lights.clone()), (0..3, vec![200, 0, 0]));
    }

    #[test]
    fn the_glow_of_a_furni_lets_clicks_through_unless_it_is_all_there_is() {
        let frame = AssetFrame { w: 1, h: 1, ..AssetFrame::default() };
        let layer = |ink, ignore_mouse| Layer {
            frame,
            x: 0,
            y: 0,
            relative_depth: 0.0,
            alpha: 255,
            color: 0xFFFFFF,
            ink,
            ignore_mouse,
            external: false,
            shadow: false,
            tag: SpriteTag::Plain,
        };
        let substances = |layers: &[Layer]| {
            let mut painter = Painter::default();
            painter.layers(TexRect { page: 0, x: 0, y: 0, w: 1, h: 1 }, [0.0; 2], 0.0, layers, Some(Target::Furni(1)));
            painter.hits.from_nearest(|_| true).iter().map(|hit| hit.substance).collect::<Vec<_>>()
        };
        assert_eq!(substances(&[layer(Ink::Normal, false), layer(Ink::Add, false)]), [Substance::Solid, Substance::Glow]);
        assert_eq!(substances(&[layer(Ink::Normal, true), layer(Ink::Add, false)]), [Substance::Solid]);
    }
}
