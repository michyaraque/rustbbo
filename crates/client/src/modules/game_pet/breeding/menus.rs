use proto::messages::{RoomPet, UnitKind};
use ui::animation::Fading;

use crate::host::{Ctx, Frame, State};
use crate::modules::game_pet::{index_of, pet_type, room_pet};
use crate::widgets::context_menu::bubble::{Bubble, Click, Shown};
use crate::widgets::context_menu::locate;

const BREED: &str = "breed";

struct Partner {
    index: i32,
    bubble: Bubble,
}

#[derive(Default)]
pub struct BreedMenus {
    asker: i32,
    partners: Vec<Partner>,
}

fn can_breed(state: &State, me: i32, pet: &RoomPet) -> bool {
    let owner_present = || state.units.map.values().any(|unit| unit.info.kind == UnitKind::User && unit.info.web_id == pet.owner_id);
    pet.can_breed && (pet.has_breeding_permission || pet.owner_id == me) && owner_present()
}

fn partners(state: &State, asker: i32) -> Vec<i32> {
    let (Some((unit, _)), Some(me)) = (room_pet(state, asker), state.me.as_ref()) else { return Vec::new() };
    let kind = pet_type(&unit.info.figure);
    let mut indexes: Vec<i32> = state
        .units
        .map
        .values()
        .filter(|unit| unit.info.index != asker && pet_type(&unit.info.figure) == kind)
        .filter(|unit| unit.info.pet.as_ref().is_some_and(|pet| can_breed(state, me.id, pet)))
        .map(|unit| unit.info.index)
        .collect();
    indexes.sort_unstable();
    indexes
}

impl BreedMenus {
    pub fn clear(&mut self) {
        self.partners.clear();
    }

    pub fn show(&mut self, ctx: &mut Ctx, pet_id: i32) {
        self.clear();
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(boot), Some(asker)) = (state.boot.clone(), index_of(state, pet_id)) else { return };
        let ui = &boot.content.ui;
        self.asker = asker;
        for index in partners(state, asker) {
            let Some((unit, _)) = room_pet(state, index) else { continue };
            let bubble = Bubble::new(&ui.pets.breeding.menu.root, &ui.minimized_menu.root, Fading::Stays, now_ms)
                .named(&unit.info.name)
                .showing(Some(BREED));
            self.partners.push(Partner { index, bubble: bubble.sized(state) });
        }
    }

    pub fn forget(&mut self, index: i32) {
        if index == self.asker {
            self.clear();
        }
        self.partners.retain(|partner| partner.index != index);
    }

    pub fn hover(&mut self, state: &State, x: i32, y: i32) {
        self.partners.iter_mut().for_each(|partner| partner.bubble.hover(state, x, y));
    }

    pub fn chosen(&mut self, state: &mut State, x: i32, y: i32) -> Option<[i32; 2]> {
        let (click, index) = self.partners.iter_mut().find_map(|partner| Some((partner.bubble.clicked(state, x, y)?, partner.index)))?;
        if click == Click::Inside {
            return None;
        }
        self.clear();
        Some([self.asker, index])
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame, now_ms: f64) {
        if self.partners.is_empty() {
            return;
        }
        if state.units.get(self.asker).is_none() {
            return self.clear();
        }
        self.partners.retain_mut(|partner| {
            if state.units.get(partner.index).is_none() {
                return false;
            }
            let Some(place) = locate::unit(state, partner.index) else { return true };
            partner.bubble.draw(state, frame, place, now_ms) == Shown::Kept
        });
    }
}
