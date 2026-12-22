use proto::messages::{CustomizePetWithFurni, UnitKind};
use ui::layout::Node;

use super::customize::{Product, customized, dye};
use super::request::{ProductUse, Source};
use crate::content::pets::PetProductLayouts;
use crate::host::State;
use crate::imaging::pet_image::pet_figure;
use crate::modules::game_pet::preview::{PetSubject, Preview, Subject};
use crate::modules::game_pet::{fill, fit, grown_posture, room_pet, set_content, titled};
use crate::windows::dialog::Dialog;

const PREVIEW: &str = "preview_image";
const PREVIEW_SIZE: (i32, i32) = (122, 130);
const PREVIEW_BACKGROUND: &str = "use_product_preview_bg_png";
const WITHERED: &str = "rip";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Use,
    Close,
    ShowPet,
}

pub struct Confirmation {
    pub dialog: Dialog,
    pub preview: Preview,
    pub index: i32,
    pub source: Source,
    pet_id: i32,
}

fn layouts(layouts: &PetProductLayouts, product: Product) -> (&Node, &Node) {
    let (frame, content) = match product {
        Product::Shampoo => (&layouts.frame, &layouts.shampoo),
        Product::CustomPart => (&layouts.frame, &layouts.custom_part),
        Product::CustomPartShampoo => (&layouts.frame, &layouts.custom_part_shampoo),
        Product::Saddle => (&layouts.frame, &layouts.saddle),
        Product::Revive => (&layouts.revive_frame, &layouts.revive),
        Product::Rebreed => (&layouts.rebreed_frame, &layouts.rebreed),
        Product::Fertilize => (&layouts.fertilize_frame, &layouts.fertilize),
    };
    (&frame.root, &content.root)
}

fn plant_posture(posture: &str, level: i32) -> String {
    if posture == WITHERED { grown_posture(level) } else { posture.to_string() }
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|name| match name.as_str() {
        "save_button" => Some(Answer::Use),
        "header_button_close" | "cancel_text" => Some(Answer::Close),
        "preview_image_region" => Some(Answer::ShowPet),
        _ => None,
    })
}

impl Confirmation {
    pub fn open(state: &mut State, using: &ProductUse, index: i32) -> Option<Self> {
        let product = using.product?;
        let boot = state.boot.clone()?;
        let furni = boot.gamedata.furnidata.floor(using.type_id)?;
        let (unit, pet) = room_pet(state, index)?;
        let (frame, content) = layouts(&boot.content.ui.pets.products, product);
        let mut window = titled(frame, "name", &unit.info.name);
        set_content(&mut window, content.clone());
        if !matches!(product, Product::Rebreed | Product::Fertilize) {
            fill(&mut window, &["description"], "productName", &furni.name);
        }
        fill(&mut window, &["plant_name"], "name", &unit.info.name);
        fill(&mut window, &["plant_rarity_level"], "level", &pet.rarity_level.to_string());
        fill(&mut window, &["plant_description"], "name", &pet.owner_name);
        let posture = product.is_for_plants().then(|| unit.pet.as_ref().map_or(WITHERED, |pet| pet.object.posture.as_str()));
        let subject = customized(product, &furni.custom_params, pet_figure(&unit.info.figure)).map(|figure| {
            let posture = posture.map(|posture| plant_posture(posture, pet.level));
            Subject::Pet(PetSubject { figure, posture, dye: dye(product, &furni.custom_params) })
        });
        let pet_id = unit.info.web_id;
        fit(&mut window, state);
        let preview = Preview::new(PREVIEW, PREVIEW_SIZE, subject).over(PREVIEW_BACKGROUND);
        Some(Self { dialog: Dialog::new(window), preview, index, source: using.source, pet_id })
    }

    pub fn message(&self) -> CustomizePetWithFurni {
        CustomizePetWithFurni { item_id: self.source.item_id(), pet_id: self.pet_id }
    }

    pub fn is_outdated(&self, state: &State) -> bool {
        let pet = state.units.get(self.index).is_some_and(|unit| unit.info.kind == UnitKind::Pet);
        !pet || !self.source.is_available(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withered_plants_are_previewed_revived() {
        assert_eq!(plant_posture("rip", 4), "grw4");
        assert_eq!(plant_posture("rip", 7), "std");
        assert_eq!(plant_posture("grw2", 5), "grw2");
    }

    #[test]
    fn answers_follow_the_clicked_element() {
        let path = |name: &str| vec!["frame".to_string(), name.to_string()];
        assert_eq!(classify(&path("save_button")), Some(Answer::Use));
        assert_eq!(classify(&path("cancel_text")), Some(Answer::Close));
        assert_eq!(classify(&path("preview_image_region")), Some(Answer::ShowPet));
        assert_eq!(classify(&path("description")), None);
    }
}
