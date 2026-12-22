use proto::messages::{RoomPet, UnitKind};

use super::customize::{Product, Saddle, target_type};
use crate::host::State;
use crate::modules::game_pet::{GROWN_LEVEL, PetRequest, pet_type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Room(i32),
    Inventory(i32),
}

impl Source {
    pub fn item_id(self) -> i32 {
        match self {
            Self::Room(id) | Self::Inventory(id) => id,
        }
    }

    pub fn is_available(self, state: &State) -> bool {
        match self {
            Self::Room(id) => state.furni.floor.contains_key(&id),
            Self::Inventory(_) => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductUse {
    pub source: Source,
    pub type_id: i32,
    pub product: Option<Product>,
    pet_type: i32,
    owner_id: i32,
}

impl ProductUse {
    pub fn of(state: &State, request: &PetRequest) -> Option<Self> {
        let me = state.me.as_ref()?.id;
        let (source, type_id) = match *request {
            PetRequest::UseFurni { furni_id } => {
                let object = &state.furni.floor.get(&furni_id)?.object;
                (Source::Room(furni_id), (me > 0 && object.owner_id == me).then_some(object.type_id)?)
            }
            PetRequest::UseOwnedFurni { item_id, type_id } => (Source::Inventory(item_id), type_id),
            _ => return None,
        };
        let furni = state.boot.as_ref()?.gamedata.furnidata.floor(type_id)?;
        let pet_type = target_type(&furni.custom_params)?;
        Some(Self { source, type_id, product: Product::of_category(furni.special_type), pet_type, owner_id: me })
    }

    fn accepts(&self, figure: &str, pet: &RoomPet) -> bool {
        let grown = pet.level >= GROWN_LEVEL;
        pet.owner_id == self.owner_id
            && pet_type(figure) == self.pet_type
            && match self.product {
                Some(Product::Revive) => pet.can_revive,
                Some(Product::Rebreed) => grown && !pet.can_revive && !pet.can_breed,
                Some(Product::Fertilize) => !grown && !pet.can_revive,
                _ => true,
            }
    }

    pub fn targets(&self, state: &State) -> Vec<Target> {
        let mut targets: Vec<Target> = state
            .units
            .map
            .values()
            .filter(|unit| unit.info.kind == UnitKind::Pet)
            .filter_map(|unit| {
                let pet = unit.info.pet.as_ref().filter(|pet| self.accepts(&unit.info.figure, pet))?;
                let saddle = if pet.has_saddle { Saddle::Worn } else { Saddle::Missing };
                Some(Target { index: unit.info.index, saddle })
            })
            .collect();
        targets.sort_unstable_by_key(|target| target.index);
        targets
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub index: i32,
    pub saddle: Saddle,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn using(product: Product, pet_type: i32) -> ProductUse {
        ProductUse { source: Source::Room(1), type_id: 1, product: Some(product), pet_type, owner_id: 7 }
    }

    fn plant(level: i32) -> RoomPet {
        RoomPet { owner_id: 7, level, ..RoomPet::default() }
    }

    #[test]
    fn plant_products_need_the_right_moment_of_the_plant() {
        const FIGURE: &str = "16 1 FFFFFF 0";
        let dead = RoomPet { can_revive: true, ..plant(7) };
        assert!(using(Product::Revive, 16).accepts(FIGURE, &dead) && !using(Product::Revive, 16).accepts(FIGURE, &plant(7)));
        assert!(using(Product::Rebreed, 16).accepts(FIGURE, &plant(7)) && !using(Product::Rebreed, 16).accepts(FIGURE, &plant(6)));
        let fertile = RoomPet { can_breed: true, ..plant(7) };
        assert!(!using(Product::Rebreed, 16).accepts(FIGURE, &fertile));
        assert!(using(Product::Fertilize, 16).accepts(FIGURE, &plant(3)) && !using(Product::Fertilize, 16).accepts(FIGURE, &plant(7)));
    }

    #[test]
    fn products_only_fit_own_pets_of_their_type() {
        let shampoo = using(Product::Shampoo, 15);
        assert!(shampoo.accepts("15 1 FFFFFF 0", &plant(1)));
        assert!(!shampoo.accepts("0 1 FFFFFF 0", &plant(1)));
        assert!(!shampoo.accepts("15 1 FFFFFF 0", &RoomPet { owner_id: 8, ..plant(1) }));
    }
}
