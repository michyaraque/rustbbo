use avatar::compose::{Composer, Portrait};
use avatar::figure::parse_figure;
use render::Quad;

use super::portrait::Faces;
use crate::host::State;

const DEFAULT_FIGURE: &str = "hd-180-1.ch-210-66.lg-270-82.sh-290-81";
const CANVAS: (i32, i32) = (90, 130);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Whole,
    Cropped,
}

pub struct Likeness {
    portrait: Portrait,
    cut: Cut,
    figure: Option<String>,
    quads: Vec<Quad>,
    size: (i32, i32),
    settled: Option<u64>,
}

impl Likeness {
    pub const fn new(portrait: Portrait, cut: Cut) -> Self {
        Self { portrait, cut, figure: None, quads: Vec::new(), size: CANVAS, settled: None }
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn show(&mut self, composer: &mut Composer, state: &mut State, figure: &str) {
        let epoch = state.assets.epoch();
        let same = self.figure.as_deref() == Some(figure);
        if same && self.settled == Some(epoch) {
            return;
        }
        let Some(boot) = state.boot.as_ref() else { return };
        if !same {
            self.figure = Some(figure.to_owned());
        }
        let entries = parse_figure(if figure.is_empty() { DEFAULT_FIGURE } else { figure });
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        match self.cut {
            Cut::Whole => faces.canvas(composer, &entries, self.portrait, &mut self.quads),
            Cut::Cropped => {
                let size = faces.at_origin(composer, &entries, self.portrait, &mut self.quads);
                if !self.quads.is_empty() {
                    self.size = size;
                }
            }
        }
        if figure.is_empty() {
            for quad in &mut self.quads {
                *quad = quad.greyscale();
            }
        }
        self.settled = (!self.quads.is_empty() && faces.pin(composer, &entries)).then_some(epoch);
    }
}
