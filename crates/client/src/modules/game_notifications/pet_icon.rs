use proto::messages::PetFigure;
use render::Quad;
use ui::layout::Node;

use super::bubble::ICON_TAG;
use crate::host::State;
use crate::imaging::image_box;
use crate::imaging::pet_image::{PetImages, PetLook};

pub const SLOT: &str = "pet_icon";
const SIZE: (i32, i32) = (50, 50);
const DIRECTION: i32 = 135;
const SCALE: i32 = 32;

pub struct PetIcon {
    figure: PetFigure,
    image: Vec<Quad>,
    epoch: Option<u64>,
}

impl PetIcon {
    pub fn new(mut figure: PetFigure) -> Self {
        figure.custom_parts.clear();
        Self { figure, image: Vec::new(), epoch: None }
    }

    pub fn image(&self) -> &[Quad] {
        &self.image
    }

    pub fn refresh(&mut self, state: &mut State, images: &mut PetImages) {
        let epoch = state.assets.epoch();
        let Some(boot) = state.boot.as_ref().filter(|_| self.epoch != Some(epoch)) else { return };
        let look = PetLook { figure: &self.figure, direction: DIRECTION, scale: SCALE, full_body: false, posture: None };
        if images.render(&mut state.assets, &boot.gamedata, look, &mut self.image).is_some() {
            self.epoch = Some(epoch);
            image_box::centre(&mut self.image, SIZE);
        } else {
            self.image.clear();
        }
    }
}

pub fn name_slot(root: &mut Node) {
    if let Some(icon) = root.find_tag_mut(ICON_TAG) {
        icon.name = SLOT.into();
    }
}
