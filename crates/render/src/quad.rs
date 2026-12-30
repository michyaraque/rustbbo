use std::hash::{Hash, Hasher};

use crate::atlas::TexRect;
use crate::filter::Filter;
use crate::retained::Retained;
use crate::scene::Scene;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Blend {
    #[default]
    Normal,
    Add,
    Darken,
    Multiply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Garment {
    pub order: u8,
    pub is_shaped: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub origin: [f32; 2],
    pub axis_x: [f32; 2],
    pub axis_y: [f32; 2],
    pub tex: TexRect,
    pub repeat: [f32; 2],
    pub offset: [f32; 2],
    pub color: [u8; 4],
    pub add: [u8; 3],
    pub clip: Clip,
    pub greyscale: bool,
    pub halved: bool,
    pub blend: Blend,
    pub filter: Option<FilterId>,
    pub opacity: f32,
    pub garment: Garment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FilterId(pub(crate) u16);

impl FilterId {
    pub fn of(self, filters: &[Filter]) -> Option<&Filter> {
        filters.get(usize::from(self.0))
    }
}

pub(crate) const GREYSCALE: u8 = 4;
pub(crate) const ADDITIVE: u8 = 8;
pub(crate) const HALVED: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Clip {
    #[default]
    None,
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
}

impl Clip {
    pub fn within(self, outer: Clip) -> Clip {
        match (self, outer) {
            (Clip::None, outer) => outer,
            (Clip::Rect { x, y, w, h }, Clip::Rect { x: left, y: top, w: width, h: height }) => {
                let (from, to) = ((x.max(left), y.max(top)), ((x + w).min(left + width), (y + h).min(top + height)));
                Clip::Rect { x: from.0, y: from.1, w: (to.0 - from.0).max(0.0), h: (to.1 - from.1).max(0.0) }
            }
            (own, _) => own,
        }
    }

    pub(crate) fn encode(self) -> ([f32; 4], u8) {
        match self {
            Clip::None => ([0.0; 4], 0),
            Clip::Rect { x, y, w, h } => ([x, y, x + w, y + h], 1),
            Clip::Circle { cx, cy, r } => ([cx, cy, r, 0.0], 2),
        }
    }
}

struct Halved {
    start: f32,
    length: f32,
    repeat: f32,
    offset: f32,
    offset_back: f32,
}

impl Halved {
    fn of(from: i32, length: i32) -> Self {
        let (start, end) = (from.div_euclid(2), (from + length + 1).div_euclid(2));
        let part = |texels: i32| texels as f32 / length.max(1) as f32;
        Self {
            start: start as f32,
            length: (end - start) as f32,
            repeat: part(2 * (end - start)),
            offset: part(2 * start - from),
            offset_back: part(length - (2 * end - from)),
        }
    }
}

impl Quad {
    pub fn sprite(tex: TexRect, x: f32, y: f32, flip: bool) -> Self {
        Self {
            origin: [x, y],
            axis_x: [tex.w as f32, 0.0],
            axis_y: [0.0, tex.h as f32],
            tex,
            repeat: [if flip { -1.0 } else { 1.0 }, 1.0],
            offset: [0.0, 0.0],
            color: [255; 4],
            add: [0; 3],
            clip: Clip::None,
            greyscale: false,
            halved: false,
            blend: Blend::Normal,
            filter: None,
            opacity: 1.0,
            garment: Garment::default(),
        }
    }

    pub fn halved(tex: TexRect, x: i32, y: i32, flip: bool) -> Self {
        let across = Halved::of(x, tex.w as i32);
        let down = Halved::of(y, tex.h as i32);
        let offset = if flip { across.offset_back } else { across.offset };
        Self {
            axis_x: [across.length, 0.0],
            axis_y: [0.0, down.length],
            repeat: [if flip { -across.repeat } else { across.repeat }, down.repeat],
            offset: [offset, down.offset],
            halved: true,
            ..Self::sprite(tex, across.start, down.start, false)
        }
    }

    pub fn garment(mut self, garment: Garment) -> Self {
        self.garment = garment;
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    pub fn scaled(mut self, w: f32, h: f32) -> Self {
        self.axis_x = [w, 0.0];
        self.axis_y = [0.0, h];
        self
    }

    pub fn tint(mut self, rgb: u32, alpha: u8) -> Self {
        self.color = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha];
        self
    }

    pub fn brighten(mut self, rgb: u32) -> Self {
        self.add = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
        self
    }

    pub fn translated(mut self, dx: f32, dy: f32) -> Self {
        self.origin = [self.origin[0] + dx, self.origin[1] + dy];
        self.clip = match self.clip {
            Clip::None => Clip::None,
            Clip::Rect { x, y, w, h } => Clip::Rect { x: x + dx, y: y + dy, w, h },
            Clip::Circle { cx, cy, r } => Clip::Circle { cx: cx + dx, cy: cy + dy, r },
        };
        self
    }

    pub fn greyscale(mut self) -> Self {
        self.greyscale = true;
        self
    }

    pub fn clip(mut self, clip: Clip) -> Self {
        self.clip = clip;
        self
    }

    pub fn blend(mut self, blend: Blend) -> Self {
        self.blend = blend;
        self
    }

    pub fn filter(mut self, filter: Option<FilterId>) -> Self {
        self.filter = filter;
        self
    }

    pub fn fingerprint(&self, h: &mut impl Hasher) {
        let Quad { origin, axis_x, axis_y, tex, repeat, offset, color, add, clip, greyscale, halved, blend, filter, opacity, garment } =
            self;
        for v in [origin, axis_x, axis_y, repeat, offset].into_iter().flatten() {
            v.to_bits().hash(h);
        }
        let (bounds, mode) = clip.encode();
        for v in bounds {
            v.to_bits().hash(h);
        }
        (tex, color, add, mode, greyscale, halved, blend, filter, opacity.to_bits(), garment).hash(h);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoomProxy {
    pub quads: std::ops::Range<usize>,
    pub pivot: [f32; 2],
    pub scale: f32,
}

#[derive(Default)]
pub struct DrawList {
    pub quads: Vec<Quad>,
    pub proxy: Option<ZoomProxy>,
    pub scene: Scene,
    pub retained: Retained,
    filters: Vec<Filter>,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.quads.clear();
        self.proxy = None;
        self.scene.clear();
        self.filters.clear();
        self.retained.sweep();
    }

    pub fn push(&mut self, q: Quad) {
        self.quads.push(q);
    }

    pub fn filter(&mut self, filter: &Filter) -> FilterId {
        intern(&mut self.filters, filter)
    }

    pub fn filters(&self) -> &[Filter] {
        &self.filters
    }

    pub fn append(&mut self, other: &mut DrawList) {
        if other.filters.is_empty() {
            self.quads.append(&mut other.quads);
            return;
        }
        self.extend_from(&other.filters, other.quads.drain(..));
        other.filters.clear();
    }

    pub fn extend_from(&mut self, filters: &[Filter], quads: impl Iterator<Item = Quad>) {
        let own = &mut self.filters;
        self.quads.extend(quads.map(|mut q| {
            q.filter = q.filter.and_then(|id| id.of(filters)).map(|f| intern(own, f));
            q
        }));
    }
}

pub fn intern(filters: &mut Vec<Filter>, filter: &Filter) -> FilterId {
    match filters.iter().position(|f| f == filter) {
        Some(i) => FilterId(i as u16),
        None => {
            filters.push(*filter);
            FilterId((filters.len() - 1) as u16)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Clip;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Clip {
        Clip::Rect { x, y, w, h }
    }

    #[test]
    fn a_clip_stays_inside_of_the_one_around_it() {
        let list = rect(0.0, 100.0, 300.0, 200.0);
        assert_eq!(Clip::None.within(list), list);
        assert_eq!(rect(10.0, 80.0, 50.0, 50.0).within(list), rect(10.0, 100.0, 50.0, 30.0));
        assert_eq!(rect(10.0, 40.0, 50.0, 50.0).within(list), rect(10.0, 100.0, 50.0, 0.0));
    }
}
