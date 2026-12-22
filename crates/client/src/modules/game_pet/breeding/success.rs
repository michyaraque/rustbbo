use proto::messages::NestBreedingSuccess;
use ui::window::Window;

use crate::host::State;
use crate::imaging::pet_image::pet_figure;
use crate::modules::game_pet::preview::{PetSubject, Preview, Subject};
use crate::modules::game_pet::{index_of, room_pet};
use crate::windows::dialog::Dialog;

const PET_IMAGE: &str = "pet_image";
const PET_IMAGE_SIZE: (i32, i32) = (40, 40);
const RARITY_KEY: &str = "breedpets.nestbreeding.success.raritycategory.";

pub struct SuccessDialog {
    pub dialog: Dialog,
    pub preview: Preview,
}

pub fn closes(path: &[String]) -> bool {
    path.iter().any(|name| matches!(name.as_str(), "header_button_close" | "button.ok"))
}

impl SuccessDialog {
    pub fn open(state: &mut State, success: NestBreedingSuccess) -> Option<Self> {
        let boot = state.boot.clone()?;
        let (unit, _) = room_pet(state, index_of(state, success.pet_id)?)?;
        let mut window = Window::new(boot.content.ui.pets.breeding.nest_success.root.clone());
        window.caption("pet.name", unit.info.name.clone());
        let rarity = boot.gamedata.texts.get(&format!("{RARITY_KEY}{}", success.rarity_category)).unwrap_or_default();
        window.caption("pet.raritycategory", rarity);
        let subject = Subject::Pet(PetSubject::standing(pet_figure(&unit.info.figure)));
        crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        Some(Self { dialog: Dialog::new(window), preview: Preview::new(PET_IMAGE, PET_IMAGE_SIZE, Some(subject)) })
    }
}
