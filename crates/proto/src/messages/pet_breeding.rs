use super::users::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreedingState {
    Start,
    Cancel,
    Accept,
    Request,
}

impl BreedingState {
    fn from_wire(state: i32) -> Option<Self> {
        Some(match state {
            0 => Self::Start,
            1 => Self::Cancel,
            2 => Self::Accept,
            3 => Self::Request,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetBreeding {
    pub state: Option<BreedingState>,
    pub own_pet_id: i32,
    pub other_pet_id: i32,
}

impl PetBreeding {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { state: BreedingState::from_wire(r.int()?), own_pet_id: r.int()?, other_pet_id: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreedPets {
    pub state: BreedingState,
    pub pet_id: i32,
    pub other_pet_id: i32,
}

impl Outgoing for BreedPets {
    const NAME: &'static str = "BreedPets";
    fn write(&self, w: &mut Writer) {
        w.int(self.state as i32).int(self.pet_id).int(self.other_pet_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BredSeed {
    pub stuff_id: i32,
    pub class_id: i32,
    pub product_code: String,
    pub user_id: i32,
    pub user_name: String,
    pub rarity_level: i32,
    pub has_mutation: bool,
}

impl BredSeed {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            stuff_id: r.int()?,
            class_id: r.int()?,
            product_code: r.string()?,
            user_id: r.int()?,
            user_name: r.string()?,
            rarity_level: r.int()?,
            has_mutation: r.bool()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.stuff_id).int(self.class_id).str(&self.product_code).int(self.user_id).str(&self.user_name);
        w.int(self.rarity_level).bool(self.has_mutation);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetBreedingResult {
    pub seeds: [BredSeed; 2],
}

impl PetBreedingResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { seeds: [BredSeed::parse(r)?, BredSeed::parse(r)?] })
    }

    pub fn write(&self, w: &mut Writer) {
        self.seeds.iter().for_each(|seed| seed.write(w));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreedingPet {
    pub pet_id: i32,
    pub name: String,
    pub level: i32,
    pub figure: String,
    pub owner: String,
}

impl BreedingPet {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet_id: r.int()?, name: r.string()?, level: r.int()?, figure: r.string()?, owner: r.string()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).str(&self.name).int(self.level).str(&self.figure).str(&self.owner);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RarityCategory {
    pub chance: i32,
    pub breeds: Vec<i32>,
}

impl RarityCategory {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let chance = r.int()?;
        let breeds = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { chance, breeds })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.chance).int(self.breeds.len() as i32);
        for &breed in &self.breeds {
            w.int(breed);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmBreedingRequest {
    pub nest_id: i32,
    pub pets: [BreedingPet; 2],
    pub rarity_categories: Vec<RarityCategory>,
    pub result_pet_type: i32,
}

impl ConfirmBreedingRequest {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (nest_id, pets) = (r.int()?, [BreedingPet::parse(r)?, BreedingPet::parse(r)?]);
        let rarity_categories = (0..r.int()?.max(0)).map(|_| RarityCategory::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { nest_id, pets, rarity_categories, result_pet_type: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.nest_id);
        self.pets.iter().for_each(|pet| pet.write(w));
        w.int(self.rarity_categories.len() as i32);
        self.rarity_categories.iter().for_each(|category| category.write(w));
        w.int(self.result_pet_type);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreedingOutcome {
    Success,
    NoNestFound,
    PetsMissing,
    InvalidName,
    Unknown(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmBreedingResult {
    pub nest_id: i32,
    pub outcome: BreedingOutcome,
}

impl ConfirmBreedingResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let nest_id = r.int()?;
        let outcome = match r.int()? {
            0 => BreedingOutcome::Success,
            1 => BreedingOutcome::NoNestFound,
            2 => BreedingOutcome::PetsMissing,
            3 => BreedingOutcome::InvalidName,
            other => BreedingOutcome::Unknown(other),
        };
        Ok(Self { nest_id, outcome })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NestBreedingSuccess {
    pub pet_id: i32,
    pub rarity_category: i32,
}

impl NestBreedingSuccess {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet_id: r.int()?, rarity_category: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmPetBreeding {
    pub nest_id: i32,
    pub name: String,
    pub pet_id: i32,
    pub other_pet_id: i32,
}

impl Outgoing for ConfirmPetBreeding {
    const NAME: &'static str = "ConfirmPetBreeding";
    fn write(&self, w: &mut Writer) {
        w.int(self.nest_id).str(&self.name).int(self.pet_id).int(self.other_pet_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn breeding_states_follow_the_wire_order() {
        let bytes = body(|w| {
            w.int(3).int(11).int(12);
        });
        let parsed = PetBreeding::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(parsed, PetBreeding { state: Some(BreedingState::Request), own_pet_id: 11, other_pet_id: 12 });
        let sent = body(|w| BreedPets { state: BreedingState::Accept, pet_id: 11, other_pet_id: 12 }.write(w));
        assert_eq!(PetBreeding::parse(&mut Reader::new(&sent)).unwrap().state, Some(BreedingState::Accept));
    }

    #[test]
    fn breeding_results_carry_both_seeds() {
        let seed = |stuff_id| BredSeed { stuff_id, class_id: 7, user_name: "Alma".into(), rarity_level: 3, ..BredSeed::default() };
        let result = PetBreedingResult { seeds: [seed(5), BredSeed { has_mutation: true, ..seed(-1) }] };
        let bytes = body(|w| result.write(w));
        assert_eq!(PetBreedingResult::parse(&mut Reader::new(&bytes)).unwrap(), result);
    }

    #[test]
    fn nest_requests_list_their_rarity_categories() {
        let pet = |pet_id| BreedingPet { pet_id, name: "Biscuit".into(), level: 4, figure: "0 1 FFFFFF".into(), owner: "Alma".into() };
        let request = ConfirmBreedingRequest {
            nest_id: 9,
            pets: [pet(1), pet(2)],
            rarity_categories: vec![RarityCategory { chance: 60, breeds: vec![1, 2] }, RarityCategory { chance: 5, breeds: Vec::new() }],
            result_pet_type: 25,
        };
        let bytes = body(|w| request.write(w));
        assert_eq!(ConfirmBreedingRequest::parse(&mut Reader::new(&bytes)).unwrap(), request);
        let refused = body(|w| {
            w.int(9).int(3);
        });
        assert_eq!(ConfirmBreedingResult::parse(&mut Reader::new(&refused)).unwrap().outcome, BreedingOutcome::InvalidName);
    }
}
