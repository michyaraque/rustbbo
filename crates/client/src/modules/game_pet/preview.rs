use assets::gamedata::{Gamedata, color_index};
use proto::messages::PetFigure;
use render::Quad;

use crate::engine::assets::AssetStore;
use crate::host::State;
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::imaging::image_box;
use crate::imaging::pet_image::{KEY_PREFIX, PetImages, PetLook};

const DIRECTION: i32 = 90;
const SCALE: i32 = 64;
const INITIAL_STATE: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Pet(PetSubject),
    Furni(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetSubject {
    pub figure: PetFigure,
    pub posture: Option<String>,
    pub dye: Option<String>,
}

impl PetSubject {
    pub fn standing(figure: PetFigure) -> Self {
        Self { figure, posture: Some("std".into()), dye: None }
    }
}

#[derive(Default)]
pub struct PreviewPainter {
    furni: FurniImages,
    pets: PetImages,
}

pub struct Preview {
    slot: String,
    size: (i32, i32),
    background: Option<&'static str>,
    subject: Option<Subject>,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

fn dyed_palette(assets: &mut AssetStore, gamedata: &Gamedata, figure: &PetFigure, tag: &str) -> Option<i32> {
    let name = gamedata.pets.name(figure.type_id)?;
    let palettes = &assets.pet(&format!("{KEY_PREFIX}{name}"), name, gamedata)?.library.palettes;
    let current = figure.palette_id.to_string();
    let breed = palettes.iter().find(|palette| *palette.id == *current).map(|palette| palette.breed);
    let dyed = palettes.iter().find(|palette| palette.tag_name() == tag && Some(palette.breed) == breed);
    Some(dyed.and_then(|palette| palette.id.parse().ok()).unwrap_or(figure.palette_id))
}

impl PreviewPainter {
    fn paint(&mut self, state: &mut State, subject: &Subject, out: &mut Vec<Quad>) -> bool {
        let Some(boot) = state.boot.as_ref() else { return false };
        let (assets, gamedata) = (&mut state.assets, &boot.gamedata);
        match subject {
            Subject::Furni(class) => {
                let look = FurniLook { class, state: INITIAL_STATE, color: color_index(class) };
                self.furni.oriented(assets, gamedata, look, DIRECTION, [0.0, 0.0], out);
                !out.is_empty()
            }
            Subject::Pet(pet) => {
                let mut figure = pet.figure.clone();
                if let Some(tag) = &pet.dye {
                    let Some(palette) = dyed_palette(assets, gamedata, &figure, tag) else { return false };
                    figure.palette_id = palette;
                }
                let look =
                    PetLook { figure: &figure, direction: DIRECTION, scale: SCALE, full_body: true, posture: pet.posture.as_deref() };
                self.pets.render(assets, gamedata, look, out).is_some()
            }
        }
    }
}

impl Preview {
    pub fn new(slot: impl Into<String>, size: (i32, i32), subject: Option<Subject>) -> Self {
        Self { slot: slot.into(), size, background: None, subject, quads: Vec::new(), drawn: None }
    }

    pub fn over(mut self, background: &'static str) -> Self {
        self.background = Some(background);
        self
    }

    pub fn refresh(&mut self, painter: &mut PreviewPainter, state: &mut State) {
        let epoch = state.assets.epoch();
        if self.drawn == Some(epoch) {
            return;
        }
        let mut subject = Vec::new();
        let mut complete = self.subject.as_ref().is_none_or(|shown| painter.paint(state, shown, &mut subject));
        if !complete {
            subject.clear();
        }
        image_box::centre(&mut subject, self.size);
        self.quads.clear();
        if let (Some(name), Some(boot)) = (self.background, state.boot.as_ref()) {
            let image = state.assets.image(name, || boot.content.ui.url(name));
            complete &= image.is_some();
            self.quads.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
        }
        self.quads.append(&mut subject);
        self.drawn = complete.then_some(epoch);
    }

    pub fn bitmap(&self) -> (&str, &[Quad]) {
        (&self.slot, &self.quads)
    }
}
