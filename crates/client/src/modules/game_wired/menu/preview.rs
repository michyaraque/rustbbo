use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::{PetCustomPart, PetFigure};
use render::Quad;
use room::pet::PetFigureData;

use crate::furni_image::{FurniImages, FurniLook};
use crate::host::State;
use crate::pet_image::{PetImages, PetLook};
use crate::portrait::Faces;

const SOUTH_EAST: u8 = 2;
const PET_DIRECTION: i32 = 2 * 45;
const PET_SCALE: i32 = 64;
const PET_POSTURE: &str = "std";
const FURNI_DIRECTION: i32 = 180;

pub const FULL_BODY: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
pub const HEAD_ONLY: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };

pub fn pet_figure(figure: &str) -> PetFigure {
    let d = PetFigureData::parse(&figure.replace("NaN", ""));
    PetFigure {
        type_id: d.type_id.unwrap_or(0),
        palette_id: d.palette_id.unwrap_or(0),
        color: format!("{:06X}", d.color.unwrap_or(room::pet::DEFAULT_COLOR)),
        breed_id: 0,
        custom_parts: d
            .custom_parts
            .iter()
            .map(|p| PetCustomPart { layer_id: p.layer_id, part_id: p.part_id, palette_id: p.palette_id })
            .collect(),
    }
}

#[derive(Default)]
pub struct Previewer {
    composer: Composer,
    furni: FurniImages,
    pets: PetImages,
    figure: (String, Vec<FigureEntry>),
    pet: (String, Option<PetFigure>),
    pub quads: Vec<Quad>,
}

pub enum Subject<'a> {
    Floor(i32),
    Wall(i32),
    Avatar(&'a str, Portrait),
    Pet(&'a str),
}

impl Previewer {
    pub fn render(&mut self, state: &mut State, subject: Subject, center: [f32; 2]) {
        self.quads.clear();
        let Some(boot) = state.boot.clone() else { return };
        match subject {
            Subject::Floor(id) => {
                let Some(f) = state.furni.floor.get(&id) else { return };
                let look = FurniLook { class: &f.class, state: f.visual.look().state, color: f.visual.look().color_id };
                self.furni.oriented(&mut state.assets, &boot.gamedata, look, FURNI_DIRECTION, center, &mut self.quads);
            }
            Subject::Wall(id) => {
                let Some(f) = state.furni.wall.get(&id) else { return };
                let look =
                    FurniLook { class: &f.class, state: f.data.parse().unwrap_or(0), color: assets::gamedata::color_index(&f.class) };
                self.furni.oriented(&mut state.assets, &boot.gamedata, look, FURNI_DIRECTION, center, &mut self.quads);
            }
            Subject::Avatar(figure, portrait) => {
                if self.figure.0 != figure {
                    self.figure = (figure.to_string(), parse_figure(figure));
                }
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                faces.cropped(&mut self.composer, &self.figure.1, portrait, center, &mut self.quads);
            }
            Subject::Pet(figure) => {
                if self.pet.0 != figure {
                    self.pet = (figure.to_string(), Some(pet_figure(figure)));
                }
                let Some(pet) = self.pet.1.as_ref() else { return };
                let look = PetLook { figure: pet, direction: PET_DIRECTION, scale: PET_SCALE, full_body: true, posture: Some(PET_POSTURE) };
                if let Some(size) = self.pets.render(&mut state.assets, &boot.gamedata, look, &mut self.quads) {
                    let (x, y) = ((center[0] - size.w as f32 / 2.0).floor(), (center[1] - size.h as f32 / 2.0).floor());
                    crate::pet_image::place(&mut self.quads, x, y, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pet_figures_parse_from_the_room_string() {
        let f = pet_figure("15 2 ffcc00 1 1 3 4");
        assert_eq!((f.type_id, f.palette_id, f.color.as_str()), (15, 2, "FFCC00"));
        assert_eq!(f.custom_parts.len(), 1);
        assert_eq!(pet_figure("NaN 1").type_id, 0);
    }
}
