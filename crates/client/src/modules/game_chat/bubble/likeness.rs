use std::hash::{Hash, Hasher};

use avatar::figure::FigureEntry;
use proto::messages::{PetFigure, UnitKind};
use render::{ComposeKind, TexRect};
use room::pet::parse_int;

use crate::engine::compose::ImageKey;
use crate::imaging::pet_image::{PetImages, PetLook, pet_figure};
use crate::modules::game_avatar::Unit;

const PET_DIRECTION: i32 = 90;
const PET_SCALE: i32 = 32;
const COW: i32 = 35;
const PET_FACE: &str = "chat pet face";

#[derive(Debug, Clone, PartialEq)]
pub struct PetFace {
    figure: PetFigure,
    posture: Option<String>,
    key: ImageKey,
    pub color: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Likeness {
    Person(Vec<FigureEntry>),
    Pet(Box<PetFace>),
}

#[derive(Debug, Clone, Copy)]
pub enum Portrayed<'a> {
    Person(&'a [FigureEntry]),
    Pet(&'a PetFace),
}

impl PetFace {
    pub fn new(figure: &str, posture: Option<&str>) -> Self {
        let mut hasher = ahash::AHasher::default();
        (PET_FACE, figure, posture).hash(&mut hasher);
        let key = ImageKey(hasher.finish());
        let figure = pet_figure(figure);
        let color = parse_int(&figure.color, 16).and_then(|color| u32::try_from(color).ok()).unwrap_or_default();
        Self { figure, posture: posture.map(str::to_owned), key, color }
    }

    pub(super) fn image(&self, painter: &mut super::BubblePainter, bubble_height: u16) -> Option<TexRect> {
        if let Some(image) = painter.compositions.drawn_image(self.key) {
            let rows = image.h.min(bubble_height);
            return image.sub(0, image.h - rows, image.w, rows);
        }
        let look = PetLook {
            figure: &self.figure,
            direction: PET_DIRECTION,
            scale: PET_SCALE,
            full_body: self.figure.type_id == COW,
            posture: self.posture.as_deref(),
        };
        let mut quads = Vec::new();
        let size = PetImages::default().render(painter.assets, painter.gamedata, look, &mut quads)?;
        painter.compositions.request_image(self.key, (size.w as u32, size.h as u32), ComposeKind::Image, &quads);
        None
    }
}

impl Likeness {
    pub fn of(unit: &Unit) -> Self {
        match unit.info.kind {
            UnitKind::Pet => Self::Pet(Box::new(PetFace::new(&unit.info.figure, unit.posture.as_deref()))),
            _ => Self::Person(unit.figure.clone()),
        }
    }

    pub fn portrayed(&self) -> Portrayed<'_> {
        match self {
            Self::Person(figure) => Portrayed::Person(figure),
            Self::Pet(face) => Portrayed::Pet(face),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pet_face_is_shared_by_figure_and_posture_and_tints_the_bubble() {
        let sitting = PetFace::new("0 3 98A1C5", Some("sit"));
        assert_eq!(sitting, PetFace::new("0 3 98A1C5", Some("sit")));
        assert_ne!(sitting.key, PetFace::new("0 3 98A1C5", Some("std")).key);
        assert_ne!(sitting.key, PetFace::new("0 4 98A1C5", Some("sit")).key);
        assert_eq!(sitting.color, 0x98A1C5);
    }
}
