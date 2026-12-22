use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;
use ui::layout::Node;

use super::bubble::ICON_TAG;
use crate::host::State;
use crate::imaging::portrait::{FaceIcon, Faces};

pub const SLOT: &str = "friend_face";

pub struct FaceImage {
    figure: Vec<FigureEntry>,
    quads: Vec<Quad>,
    epoch: Option<u64>,
}

impl FaceImage {
    pub fn new(figure: &str) -> Self {
        Self { figure: parse_figure(figure), quads: Vec::new(), epoch: None }
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn refresh(&mut self, state: &mut State, composer: &mut Composer) -> bool {
        let epoch = state.assets.epoch();
        if self.epoch != Some(epoch)
            && let Some(boot) = state.boot.clone()
        {
            let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
            self.epoch = faces.icon(composer, &self.figure, FaceIcon::Notice, &mut self.quads).then_some(epoch);
        }
        self.epoch.is_some()
    }
}

pub fn name_slot(root: &mut Node) {
    if let Some(icon) = root.find_tag_mut(ICON_TAG) {
        icon.name = SLOT.into();
    }
}
