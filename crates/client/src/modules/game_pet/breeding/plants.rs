use proto::messages::RoomPet;
use ui::window::Window;

use crate::host::State;
use crate::imaging::pet_image::pet_figure;
use crate::modules::game_avatar::Unit;
use crate::modules::game_pet::preview::{PetSubject, Preview, Subject};
use crate::modules::game_pet::{fill, fit, room_pet, titled};
use crate::windows::dialog::Dialog;

const PREVIEW_SIZE: (i32, i32) = (122, 130);
pub const PREVIEW_BACKGROUND: &str = "breed_pets_preview_bg_png";
const PREVIEWS: [&str; 2] = ["preview_image", "preview_image2"];
const LISTS: [&str; 2] = ["plant1_itemlist", "plant2_itemlist"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    ByMe,
    ByOwner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Breed,
    Accept,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plant {
    pub index: i32,
    pub pet_id: i32,
    pub owner_id: i32,
}

pub struct PlantsDialog {
    pub dialog: Dialog,
    pub previews: [Preview; 2],
    pub plants: [Plant; 2],
}

fn plant((unit, pet): (&Unit, &RoomPet)) -> Plant {
    Plant { index: unit.info.index, pet_id: unit.info.web_id, owner_id: pet.owner_id }
}

fn describe(window: &mut Window, list: &str, (unit, pet): (&Unit, &RoomPet)) {
    fill(window, &[list, "plant_name"], "name", &unit.info.name);
    fill(window, &[list, "plant_rarity_level"], "level", &pet.rarity_level.to_string());
    fill(window, &[list, "plant_description"], "name", &pet.owner_name);
}

fn show(window: &mut Window, asked: Asked) {
    let mine = asked == Asked::ByMe;
    for (name, visible) in [("description", mine), ("save_button", mine), ("request", !mine), ("accept_button", !mine)] {
        window.show(name, visible);
    }
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|name| match name.as_str() {
        "save_button" => Some(Answer::Breed),
        "accept_button" => Some(Answer::Accept),
        "header_button_close" | "cancel_button" => Some(Answer::Cancel),
        _ => None,
    })
}

impl PlantsDialog {
    pub fn open(state: &mut State, indexes: [i32; 2], asked: Asked) -> Option<Self> {
        let boot = state.boot.clone()?;
        let pets = [room_pet(state, indexes[0])?, room_pet(state, indexes[1])?];
        let mut window = titled(&boot.content.ui.pets.breeding.plants.root, "name", &pets[0].0.info.name);
        for (list, pet) in LISTS.into_iter().zip(pets) {
            describe(&mut window, list, pet);
        }
        fill(&mut window, &["request"], "name", &pets[1].1.owner_name);
        show(&mut window, asked);
        let preview = |at: usize| {
            let figure = pet_figure(&pets[at].0.info.figure);
            Preview::new(PREVIEWS[at], PREVIEW_SIZE, Some(Subject::Pet(PetSubject::standing(figure)))).over(PREVIEW_BACKGROUND)
        };
        let (previews, plants) = ([preview(0), preview(1)], pets.map(plant));
        fit(&mut window, state);
        Some(Self { dialog: Dialog::new(window), previews, plants })
    }

    pub fn is_for(&self, indexes: [i32; 2]) -> bool {
        self.plants.map(|plant| plant.index) == indexes
    }

    pub fn needs_agreement(&self) -> bool {
        self.plants[0].owner_id != self.plants[1].owner_id
    }

    pub fn is_outdated(&self, state: &State) -> bool {
        self.plants.iter().any(|plant| state.units.get(plant.index).is_none())
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    #[test]
    fn asking_and_being_asked_show_their_own_text_and_button() {
        let names = ["description", "save_button", "request", "accept_button"];
        let children = names.map(|name| Node { name: name.into(), ..Node::default() }).to_vec();
        let mut window = Window::new(Node { children, ..Node::default() });
        show(&mut window, Asked::ByMe);
        assert_eq!(window.root.children.iter().map(|node| node.visible).collect::<Vec<_>>(), [true, true, false, false]);
        show(&mut window, Asked::ByOwner);
        assert_eq!(window.root.children.iter().map(|node| node.visible).collect::<Vec<_>>(), [false, false, true, true]);
    }

    #[test]
    fn closing_the_window_cancels_the_breeding() {
        let path = |name: &str| vec!["frame".to_string(), name.to_string()];
        assert_eq!(classify(&path("header_button_close")), Some(Answer::Cancel));
        assert_eq!(classify(&path("accept_button")), Some(Answer::Accept));
        assert_eq!(classify(&path("preview_image")), None);
    }
}
