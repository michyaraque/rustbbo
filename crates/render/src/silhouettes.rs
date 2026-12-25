use bytemuck::{Pod, Zeroable};

use crate::lighting::Projection;
use crate::quad::Quad;

pub const MOST_CASTERS: usize = 120;
pub(crate) const SIDE: u32 = 1024;
const MARGIN: f32 = 3.0;
const LARGEST_CELL: f32 = 300.0;
const ART_PIXELS: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Body,
    Pane,
    Frame,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caster {
    pub at: [f32; 3],
    pub half_width: f32,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    low: [f32; 2],
    high: [f32; 2],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Placement([f32; 4]);

const NOWHERE: Placement = Placement([0.0; 4]);

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Cell {
    pub(crate) foot: [f32; 4],
    pub(crate) anchor: [f32; 4],
    pub(crate) rect: [f32; 4],
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Silhouettes {
    pub(crate) placements: Vec<Placement>,
    pub(crate) cells: Vec<Cell>,
}

#[derive(Debug, Clone, Copy)]
struct Origin {
    pivot: [f32; 2],
    scale: f32,
}

impl Origin {
    fn staged(&self, at: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|axis| self.pivot[axis] + (at[axis] - self.pivot[axis]) / self.scale)
    }
}

fn reach(q: &Quad) -> Bounds {
    let side = |axis: usize| {
        let (origin, a, b) = (q.origin[axis], q.axis_x[axis], q.axis_y[axis]);
        (origin + a.min(0.0) + b.min(0.0), origin + a.max(0.0) + b.max(0.0))
    };
    let ((x0, x1), (y0, y1)) = (side(0), side(1));
    Bounds { low: [x0, y0], high: [x1, y1] }
}

impl Silhouettes {
    pub(crate) fn clear(&mut self) {
        self.placements.clear();
        self.cells.clear();
    }

    pub(crate) fn arrange(
        &mut self,
        projection: &Projection,
        turned: Option<([f32; 2], f32)>,
        casters: &[Caster],
        quads: &[Quad],
        casts: &[u8],
        staged: impl Iterator<Item = Option<usize>>,
    ) {
        let origin = turned.map_or(Origin { pivot: [0.0; 2], scale: 1.0 }, |(pivot, scale)| Origin { pivot, scale });
        let unit = projection.axes[0][0] / ART_PIXELS / origin.scale;
        if unit == 0.0 {
            return;
        }
        let casters = &casters[..casters.len().min(MOST_CASTERS)];
        let anchors: Vec<[f32; 2]> = casters.iter().map(|caster| origin.staged(projection.project(caster.at))).collect();
        let mut bounds: Vec<Option<Bounds>> = vec![None; casters.len()];
        for (quad, &cast) in quads.iter().zip(casts) {
            let Some(index) = usize::from(cast).checked_sub(1).filter(|&index| index < casters.len()) else { continue };
            let Bounds { low, high } = reach(quad);
            let native = |at: [f32; 2]| [(at[0] - anchors[index][0]) / unit, (at[1] - anchors[index][1]) / unit];
            let (a, b) = (native(low), native(high));
            let own = Bounds { low: [a[0].min(b[0]), a[1].min(b[1])], high: [a[0].max(b[0]), a[1].max(b[1])] };
            bounds[index] = Some(bounds[index].map_or(own, |known| Bounds {
                low: [known.low[0].min(own.low[0]), known.low[1].min(own.low[1])],
                high: [known.high[0].max(own.high[0]), known.high[1].max(own.high[1])],
            }));
        }
        let places = pack(&bounds);
        self.cells.extend(casters.iter().zip(&places).map(|(caster, place)| {
            let [x, y, z] = projection.relative(caster.at);
            let place = place.unwrap_or_default();
            Cell {
                foot: [x, y, z, caster.half_width],
                anchor: [place.anchor[0], place.anchor[1], place.zoom, if caster.shape == Shape::Frame { 1.0 } else { 0.0 }],
                rect: place.rect,
            }
        }));
        self.placements.extend(staged.map(|index| {
            let cast = index.and_then(|index| casts.get(index)).and_then(|&cast| usize::from(cast).checked_sub(1));
            let found = cast.and_then(|cast| Some((casters.get(cast)?, anchors[cast], places[cast]?)));
            found.map_or(NOWHERE, |(caster, anchor, place)| {
                let zoom = place.zoom / unit;
                let mode = if caster.shape == Shape::Pane { 2.0 } else { 1.0 };
                let shift = |axis: usize| place.anchor[axis] - anchor[axis] * zoom;
                Placement([shift(0), shift(1), zoom, mode])
            })
        }));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Place {
    anchor: [f32; 2],
    rect: [f32; 4],
    zoom: f32,
}

fn pack(bounds: &[Option<Bounds>]) -> Vec<Option<Place>> {
    let size = |bounds: &Bounds| [bounds.high[0] - bounds.low[0], bounds.high[1] - bounds.low[1]];
    let mut order: Vec<(usize, Bounds)> = bounds.iter().enumerate().filter_map(|(index, bounds)| Some((index, (*bounds)?))).collect();
    order.sort_by(|(_, a), (_, b)| size(b)[1].total_cmp(&size(a)[1]));
    let mut places = vec![None; bounds.len()];
    let (mut x, mut y, mut row) = (0.0_f32, 0.0_f32, 0.0_f32);
    for (index, bounds) in order {
        let [width, height] = size(&bounds);
        let zoom = (LARGEST_CELL / width.max(height).max(1.0)).min(1.0);
        let (wide, tall) = ((width * zoom).ceil() + 2.0 * MARGIN, (height * zoom).ceil() + 2.0 * MARGIN);
        if x + wide > SIDE as f32 {
            (x, y, row) = (0.0, y + row, 0.0);
        }
        if y + tall > SIDE as f32 {
            continue;
        }
        let corner = [x + MARGIN, y + MARGIN];
        let anchor = [corner[0] - bounds.low[0] * zoom, corner[1] - bounds.low[1] * zoom];
        places[index] = Some(Place { anchor, rect: [x + 1.0, y + 1.0, x + wide - 1.0, y + tall - 1.0], zoom });
        (x, row) = (x + wide, row.max(tall));
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::TexRect;

    const ROOM: Projection = Projection { focus: [0.0; 3], at: [100.0, 80.0], axes: [[64.0, 32.0], [-64.0, 32.0], [0.0, -64.0]] };

    #[test]
    fn a_silhouette_keeps_the_size_of_its_drawing_at_any_zoom() {
        let tex = TexRect { page: 0, x: 0, y: 0, w: 30, h: 60 };
        let quad = Quad::sprite(tex, 70.0, -40.0, false).scaled(60.0, 120.0);
        let caster = Caster { at: [0.0; 3], half_width: 0.25, shape: Shape::Body };
        let mut silhouettes = Silhouettes::default();
        silhouettes.arrange(&ROOM, None, &[caster], &[quad], &[1], [Some(0), None].into_iter());
        let [Cell { anchor, rect, .. }] = silhouettes.cells[..] else { panic!("{:?}", silhouettes.cells) };
        assert_eq!(anchor[..3], [MARGIN + 15.0, MARGIN + 60.0, 1.0]);
        assert_eq!([rect[2] - rect[0], rect[3] - rect[1]], [30.0 + 4.0, 60.0 + 4.0]);
        let Placement([x, y, zoom, mode]) = silhouettes.placements[0];
        assert_eq!([70.0 * zoom + x, -40.0 * zoom + y, mode], [MARGIN, MARGIN, 1.0]);
        assert_eq!(silhouettes.placements[1], NOWHERE);
    }

    #[test]
    fn what_does_not_fit_is_left_out() {
        let tall = Some(Bounds { low: [0.0; 2], high: [280.0, 280.0] });
        let places = pack(&[tall; 20]);
        assert_eq!(places.iter().flatten().count(), 9);
        assert!(places.iter().flatten().all(|place| place.rect[2] <= SIDE as f32 && place.rect[3] <= SIDE as f32));
    }
}
