use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use render::Quad;

use crate::host::State;
use crate::imaging::image_box;
use crate::imaging::portrait::Faces;

const BACKGROUND: &str = "mannequin_preview_bg_png";
const SIZE: (i32, i32) = (83, 130);
const DIRECTION: u8 = 2;

#[derive(Default)]
pub struct Preview {
    figure: Vec<FigureEntry>,
    composer: Composer,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

impl Preview {
    pub fn wear(&mut self, figure: Vec<FigureEntry>) {
        self.figure = figure;
        self.drawn = None;
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn paint(&mut self, state: &mut State) {
        let epoch = state.assets.epoch();
        if self.drawn == Some(epoch) {
            return;
        }
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let complete = faces.standing(&mut self.composer, &self.figure, DIRECTION, &mut self.quads);
        image_box::centre(&mut self.quads, SIZE);
        let background = state.assets.image(BACKGROUND, || boot.content.ui.url(BACKGROUND));
        if let Some(tex) = background {
            self.quads.insert(0, Quad::sprite(tex, 0.0, 0.0, false));
        }
        self.drawn = (complete && background.is_some()).then_some(epoch);
    }
}
