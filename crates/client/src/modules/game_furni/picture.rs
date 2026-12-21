use std::borrow::Cow;

use assets::gamedata::color_index;
use proto::messages::PetFigure;
use render::Quad;

use crate::host::State;
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::imaging::image_box;
use crate::imaging::pet_image::{PetImages, PetLook};

const DIRECTION: i32 = 90;
const INITIAL_STATE: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Nothing,
    Asset(Cow<'static, str>),
    Icon(String),
    Furni(String),
    Pet { figure: PetFigure, scale: i32 },
}

#[derive(Default)]
pub struct PicturePainter {
    furni: FurniImages,
    pets: PetImages,
}

impl PicturePainter {
    pub fn paint(&mut self, state: &mut State, picture: &Picture, size: (i32, i32), out: &mut Vec<Quad>) -> bool {
        out.clear();
        let Some(boot) = state.boot.as_ref() else { return false };
        let (assets, gamedata) = (&mut state.assets, &boot.gamedata);
        match picture {
            Picture::Nothing => return true,
            Picture::Asset(name) => {
                out.extend(assets.image(name, || boot.content.ui.url(name)).map(|tex| Quad::sprite(tex, 0.0, 0.0, false)))
            }
            Picture::Icon(class) => self.furni.icon(assets, gamedata, class, color_index(class), [0.0, 0.0], out),
            Picture::Furni(class) => {
                let look = FurniLook { class, state: INITIAL_STATE, color: color_index(class) };
                self.furni.oriented(assets, gamedata, look, DIRECTION, [0.0, 0.0], out);
            }
            Picture::Pet { figure, scale } => {
                let look = PetLook { figure, direction: DIRECTION, scale: *scale, full_body: true, posture: None };
                if self.pets.render(assets, gamedata, look, out).is_none() {
                    out.clear();
                }
            }
        }
        image_box::centre(out, size);
        !out.is_empty()
    }
}
