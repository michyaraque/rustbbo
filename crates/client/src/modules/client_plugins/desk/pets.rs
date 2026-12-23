use plugins::api::{PetOrder, PetsHost};
use plugins::events::EventKind;
use proto::messages::{GetPetCommands, GetPetInfo, RespectPet, UnitKind};

use super::Desk;
use crate::modules::client_plugins::translate::pets::order_number;
use crate::modules::game_chat::Voice;

impl Desk<'_, '_> {
    fn pet_name(&self, id: i32) -> Option<String> {
        let mut pets = self.ctx.state.units.map.values().filter(|unit| unit.info.kind == UnitKind::Pet);
        pets.find(|unit| unit.info.web_id == id).map(|unit| unit.info.name.clone())
    }
}

impl PetsHost for Desk<'_, '_> {
    fn ask_care(&mut self, id: i32) {
        if self.pet_name(id).is_some() {
            self.await_answer(EventKind::PetCare, id);
            self.ctx.post(&GetPetInfo(id));
        }
    }

    fn scratch(&mut self, id: i32) {
        if self.pet_name(id).is_none() {
            return;
        }
        if let Some(me) = self.ctx.state.me.as_mut().filter(|me| me.pet_respect_left > 0) {
            me.pet_respect_left -= 1;
            self.ctx.post(&RespectPet(id));
        }
    }

    fn ask_orders(&mut self, id: i32) {
        if self.pet_name(id).is_some() {
            self.await_answer(EventKind::PetOrders, id);
            self.ctx.post(&GetPetCommands(id));
        }
    }

    fn order(&mut self, id: i32, order: PetOrder) {
        let word = self.ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(&format!("pet.command.{}", order_number(order))));
        if let (Some(name), Some(word)) = (self.pet_name(id), word) {
            self.speak(Voice::Speak, &format!("{name} {word}"), None);
        }
    }
}
