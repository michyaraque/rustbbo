use crate::content::localization::Params;
use proto::messages::{CancelPetBreeding, ConfirmBreedingRequest, ConfirmPetBreeding, PetFigure, RarityCategory};
use ui::layout::Node;
use ui::window::Window;

use crate::host::{Focus, State};
use crate::imaging::pet_image::pet_figure;
use crate::modules::game_avatar::Unit;
use crate::modules::game_pet::preview::{PetSubject, Preview, Subject};
use crate::modules::game_pet::{fill, fit, index_of, room_pet, titled};
use crate::windows::dialog::{Caret, Dialog, show_input};

const INPUT: &str = "puppy.name.input";
const BUTTONS: [&str; 2] = ["save_button", "cancel_button"];
const LISTS: [&str; 2] = ["pet1_itemlist", "pet2_itemlist"];
const PREVIEWS: [&str; 2] = ["preview_image", "preview_image2"];
const PREVIEW_SIZE: (i32, i32) = (140, 70);
const BREED_COLOR: &str = "FFFFFF";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Breed,
    Cancel,
    Name,
}

pub struct NestDialog {
    pub dialog: Dialog,
    pub previews: Vec<Preview>,
    nest_id: i32,
    indexes: [i32; 2],
    pet_ids: [i32; 2],
    name: String,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "save_button" => Some(Answer::Breed),
        "header_button_close" | "cancel_button" => Some(Answer::Cancel),
        INPUT => Some(Answer::Name),
        _ => None,
    })
}

fn breed_figure(type_id: i32, breed: i32) -> PetFigure {
    PetFigure { type_id, palette_id: breed, color: BREED_COLOR.into(), breed_id: 0, custom_parts: Vec::new() }
}

fn show_chance(window: &mut Window, category: usize, chance: i32) {
    let Some(container) = window.node_mut(&format!("rarityCategory{category}.container")) else { return };
    if let Some(label) = container.children.iter_mut().find(|node| &*node.kind == "label") {
        label.caption = label.caption.fill_param("percent", &chance.to_string());
    }
}

fn list_breeds(window: &mut Window, template: &Node, pet_type: i32, categories: &[RarityCategory], previews: &mut Vec<Preview>) {
    let size = (template.rect.w, template.rect.h);
    for (at, category) in categories.iter().enumerate() {
        show_chance(window, at + 1, category.chance);
        let Some(list) = window.node_mut(&format!("breeds{}", at + 1)) else { continue };
        list.children.clear();
        for &breed in &category.breeds {
            let name = format!("breed.{breed}");
            list.children.push(Node { name: name.as_str().into(), ..template.clone() });
            previews.push(Preview::new(name, size, Some(Subject::Pet(PetSubject::standing(breed_figure(pet_type, breed))))));
        }
    }
}

fn describe(window: &mut Window, list: &str, unit: &Unit, owner: &str, level: i32) {
    fill(window, &[list, "pet_name"], "name", &unit.info.name);
    fill(window, &[list, "pet_level"], "level", &level.to_string());
    fill(window, &[list, "pet_description"], "name", owner);
}

impl NestDialog {
    pub fn open(state: &mut State, request: &ConfirmBreedingRequest) -> Option<Self> {
        let boot = state.boot.clone()?;
        let layouts = &boot.content.ui.pets.breeding;
        let indexes = [index_of(state, request.pets[0].pet_id)?, index_of(state, request.pets[1].pet_id)?];
        let pets = [room_pet(state, indexes[0])?, room_pet(state, indexes[1])?];
        let mut window = titled(&layouts.nest.root, "name", &pets[0].0.info.name);
        let mut previews = Vec::with_capacity(PREVIEWS.len());
        for (at, (unit, pet)) in pets.into_iter().enumerate() {
            describe(&mut window, LISTS[at], unit, &pet.owner_name, request.pets[at].level);
            let subject = Subject::Pet(PetSubject::standing(pet_figure(&unit.info.figure)));
            previews.push(Preview::new(PREVIEWS[at], PREVIEW_SIZE, Some(subject)));
        }
        list_breeds(&mut window, &layouts.breed.root, request.result_pet_type, &request.rarity_categories, &mut previews);
        for (index, pet) in indexes.into_iter().zip(&request.pets) {
            if let Some(info) = state.units.map.get_mut(&index).and_then(|unit| unit.info.pet.as_mut()) {
                info.level = pet.level;
            }
        }
        fit(&mut window, state);
        let pet_ids = [request.pets[0].pet_id, request.pets[1].pet_id];
        Some(Self { dialog: Dialog::new(window), previews, nest_id: request.nest_id, indexes, pet_ids, name: String::new() })
    }

    pub fn enable(&mut self) {
        BUTTONS.into_iter().for_each(|button| self.dialog.window.enable(button, true));
    }

    pub fn disable(&mut self) {
        BUTTONS.into_iter().for_each(|button| self.dialog.window.enable(button, false));
    }

    pub fn focus(&self, owner: &'static str) -> Focus {
        Focus::new(owner, INPUT, self.name.clone())
    }

    pub fn sync_name(&mut self, focus: Option<&Focus>, owner: &str) {
        let focus = focus.filter(|focus| focus.is(owner, INPUT));
        if let Some(focus) = focus
            && focus.text != self.name
        {
            self.name.clone_from(&focus.text);
        }
        show_input(&mut self.dialog.window, INPUT, &self.name, Caret::of(focus));
    }

    pub fn confirmation(&self) -> Option<ConfirmPetBreeding> {
        let [pet_id, other_pet_id] = self.pet_ids;
        (!self.name.is_empty()).then(|| ConfirmPetBreeding { nest_id: self.nest_id, name: self.name.clone(), pet_id, other_pet_id })
    }

    pub fn cancellation(&self) -> CancelPetBreeding {
        CancelPetBreeding(self.nest_id)
    }

    pub fn is_outdated(&self, state: &State) -> bool {
        self.indexes.iter().any(|&index| state.units.get(index).is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    #[test]
    fn every_category_shows_its_chance_and_breeds() {
        let label = Node { kind: "label".into(), caption: "Common %percent%%".into(), ..Node::default() };
        let container = named("rarityCategory1.container", vec![label, named("breeds1", Vec::new())]);
        let mut window = Window::new(named("", vec![container]));
        let mut previews = Vec::new();
        let categories = [RarityCategory { chance: 60, breeds: vec![3, 4] }, RarityCategory { chance: 1, breeds: vec![5] }];
        list_breeds(&mut window, &Node::default(), 25, &categories, &mut previews);
        let container = &window.root.children[0];
        assert_eq!(container.children[0].caption, "Common 60%");
        assert_eq!(container.children[1].children.iter().map(|node| &*node.name).collect::<Vec<_>>(), ["breed.3", "breed.4"]);
        assert_eq!(previews.len(), 2);
    }

    #[test]
    fn the_name_field_is_told_apart_from_the_buttons() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["element_list", "puppy_namelist", INPUT])), Some(Answer::Name));
        assert_eq!(classify(&path(&["button_list", "save_button"])), Some(Answer::Breed));
        assert_eq!(classify(&path(&["button_list", "cancel_button"])), Some(Answer::Cancel));
    }
}
