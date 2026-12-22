use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::FigureEntry;
use avatar::kind;
use render::{DrawList, Quad};

use super::look::{CATEGORIES, Look, Thumb};
use crate::host::State;
use crate::imaging::portrait::Faces;

const THUMB_DIRECTION: u8 = 2;
const FIGURE_DIRECTION: u8 = 4;
const FIGURE_SCALE: f32 = 2.0;
const THUMB_CENTER: [f32; 2] = [25.0, 26.5];

struct Drawing {
    figure: Vec<FigureEntry>,
    quads: Vec<Quad>,
    epoch: Option<u64>,
}

impl Drawing {
    fn new(figure: Vec<FigureEntry>) -> Self {
        Self { figure, quads: Vec::new(), epoch: None }
    }
}

pub struct Tile {
    pub thumb: Thumb,
    pub column: usize,
    pub row: usize,
    drawing: Drawing,
}

impl Tile {
    pub fn draw(&self, out: &mut DrawList, (x, y): (f32, f32)) {
        out.quads.extend(self.drawing.quads.iter().map(|quad| quad.translated(x, y)));
    }
}

#[derive(Default)]
pub struct Portraits {
    composer: Composer,
    pub tiles: Vec<Tile>,
    figure: Option<Drawing>,
    spare: Vec<Quad>,
}

impl Portraits {
    pub fn dress(&mut self, look: &Look, data: &avatar::figure::FigureData) {
        let previous = std::mem::take(&mut self.tiles);
        let mut kept: Vec<Drawing> = previous.into_iter().map(|tile| tile.drawing).collect();
        for (row, kind) in CATEGORIES.into_iter().enumerate() {
            for (column, thumb) in look.thumbs(data, kind).into_iter().enumerate() {
                let figure = vec![look.thumb_figure(thumb)];
                let known = kept.iter().position(|drawing| drawing.figure == figure);
                let drawing = known.map_or_else(|| Drawing::new(figure), |at| kept.swap_remove(at));
                self.tiles.push(Tile { thumb, column, row, drawing });
            }
        }
        let figure = look.figure();
        match self.figure.as_mut() {
            Some(drawing) => {
                drawing.figure = figure;
                drawing.epoch = None;
            }
            None => self.figure = Some(Drawing::new(figure)),
        }
    }

    pub fn refresh(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        let epoch = state.assets.epoch();
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for tile in self.tiles.iter_mut().filter(|tile| tile.drawing.epoch != Some(epoch)) {
            let head_only = tile.thumb.kind == kind!("hd");
            let portrait = Portrait { scale: Scale::Large, dir: THUMB_DIRECTION, head_only };
            let Drawing { figure, quads, epoch: drawn } = &mut tile.drawing;
            faces.cropped(&mut self.composer, figure, portrait, THUMB_CENTER, quads);
            *drawn = faces.pin(&mut self.composer, figure).then_some(epoch);
        }
        if let Some(drawing) = self.figure.as_mut().filter(|drawing| drawing.epoch != Some(epoch))
            && faces.standing(&mut self.composer, &drawing.figure, FIGURE_DIRECTION, &mut self.spare)
        {
            drawing.epoch = Some(epoch);
            drawing.quads.clear();
            drawing.quads.extend(self.spare.iter().map(doubled));
        }
    }

    pub fn draw_figure(&self, out: &mut DrawList, (x, y): (f32, f32)) {
        if let Some(drawing) = &self.figure {
            out.quads.extend(drawing.quads.iter().map(|quad| quad.translated(x, y)));
        }
    }
}

fn doubled(quad: &Quad) -> Quad {
    let twice = |[x, y]: [f32; 2]| [x * FIGURE_SCALE, y * FIGURE_SCALE];
    Quad { origin: twice(quad.origin), axis_x: twice(quad.axis_x), axis_y: twice(quad.axis_y), ..*quad }
}
