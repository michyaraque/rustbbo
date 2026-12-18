use super::users::{Outgoing, user_id_message};
use crate::wire::{Reader, WireResult, Writer};

user_id_message!(
    GetPetInfo,
    PetSelected,
    RespectPet,
    RemovePetFromFlat,
    TogglePetRidingPermission,
    TogglePetBreedingPermission,
    RemoveSaddleFromPet,
    PassCarryItemToPet,
    HarvestPet,
    CompostPlant,
    GetPetCommands,
);

pub const PET_ACCESS_EVERYONE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MountPet {
    pub pet_id: i32,
    pub mount: bool,
}

impl Outgoing for MountPet {
    const NAME: &'static str = "MountPet";
    fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).bool(self.mount);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetSupplement {
    Water = 0,
    Light = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GiveSupplementToPet {
    pub pet_id: i32,
    pub supplement: PetSupplement,
}

impl Outgoing for GiveSupplementToPet {
    const NAME: &'static str = "GiveSupplementToPet";
    fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).int(self.supplement as i32);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetInfo {
    pub pet_id: i32,
    pub name: String,
    pub level: i32,
    pub max_level: i32,
    pub experience: i32,
    pub experience_required: i32,
    pub energy: i32,
    pub max_energy: i32,
    pub nutrition: i32,
    pub max_nutrition: i32,
    pub respect: i32,
    pub owner_id: i32,
    pub age: i32,
    pub owner_name: String,
    pub breed_id: i32,
    pub has_free_saddle: bool,
    pub riding: bool,
    pub skill_thresholds: Vec<i32>,
    pub access_rights: i32,
    pub can_breed: bool,
    pub can_harvest: bool,
    pub can_revive: bool,
    pub rarity_level: i32,
    pub max_well_being_seconds: i32,
    pub remaining_well_being_seconds: i32,
    pub remaining_growing_seconds: i32,
    pub has_breeding_permission: bool,
}

impl PetInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (pet_id, name, level, max_level) = (r.int()?, r.string()?, r.int()?, r.int()?);
        let (experience, experience_required, energy, max_energy) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let (nutrition, max_nutrition, respect, owner_id, age) = (r.int()?, r.int()?, r.int()?, r.int()?, r.int()?);
        let (owner_name, breed_id, has_free_saddle, riding) = (r.string()?, r.int()?, r.bool()?, r.bool()?);
        let mut skill_thresholds = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<Vec<_>>>()?;
        skill_thresholds.sort_unstable();
        Ok(Self {
            pet_id,
            name,
            level,
            max_level,
            experience,
            experience_required,
            energy,
            max_energy,
            nutrition,
            max_nutrition,
            respect,
            owner_id,
            age,
            owner_name,
            breed_id,
            has_free_saddle,
            riding,
            skill_thresholds,
            access_rights: r.int()?,
            can_breed: r.bool()?,
            can_harvest: r.bool()?,
            can_revive: r.bool()?,
            rarity_level: r.int()?,
            max_well_being_seconds: r.int()?,
            remaining_well_being_seconds: r.int()?,
            remaining_growing_seconds: r.int()?,
            has_breeding_permission: r.bool()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).str(&self.name).int(self.level).int(self.max_level).int(self.experience).int(self.experience_required);
        w.int(self.energy).int(self.max_energy).int(self.nutrition).int(self.max_nutrition).int(self.respect).int(self.owner_id);
        w.int(self.age).str(&self.owner_name).int(self.breed_id).bool(self.has_free_saddle).bool(self.riding);
        w.int(self.skill_thresholds.len() as i32);
        for t in &self.skill_thresholds {
            w.int(*t);
        }
        w.int(self.access_rights).bool(self.can_breed).bool(self.can_harvest).bool(self.can_revive).int(self.rarity_level);
        w.int(self.max_well_being_seconds).int(self.remaining_well_being_seconds).int(self.remaining_growing_seconds);
        w.bool(self.has_breeding_permission);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetStatusUpdate {
    pub room_index: i32,
    pub pet_id: i32,
    pub can_breed: bool,
    pub can_harvest: bool,
    pub can_revive: bool,
    pub has_breeding_permission: bool,
}

impl PetStatusUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            room_index: r.int()?,
            pet_id: r.int()?,
            can_breed: r.bool()?,
            can_harvest: r.bool()?,
            can_revive: r.bool()?,
            has_breeding_permission: r.bool()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetLevelUpdate {
    pub room_index: i32,
    pub pet_id: i32,
    pub level: i32,
}

impl PetLevelUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_index: r.int()?, pet_id: r.int()?, level: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetCommands {
    pub pet_id: i32,
    pub all: Vec<i32>,
    pub enabled: Vec<i32>,
}

impl PetCommands {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let pet_id = r.int()?;
        let all = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        let enabled = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { pet_id, all, enabled })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).int(self.all.len() as i32);
        for c in &self.all {
            w.int(*c);
        }
        w.int(self.enabled.len() as i32);
        for c in &self.enabled {
            w.int(*c);
        }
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
    fn pet_info_round_trips_and_sorts_its_skill_thresholds() {
        let info = PetInfo {
            pet_id: 9,
            name: "Biscuit".into(),
            level: 4,
            max_level: 20,
            experience: 30,
            experience_required: 90,
            energy: 50,
            max_energy: 100,
            skill_thresholds: vec![8, 2, 5],
            access_rights: PET_ACCESS_EVERYONE,
            has_free_saddle: true,
            rarity_level: -1,
            has_breeding_permission: true,
            ..Default::default()
        };
        let parsed = PetInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap();
        assert_eq!(parsed.skill_thresholds, vec![2, 5, 8]);
        assert_eq!(PetInfo { skill_thresholds: vec![8, 2, 5], ..parsed }, info);
    }

    #[test]
    fn pet_commands_and_updates_parse_in_order() {
        let commands = PetCommands { pet_id: 3, all: vec![0, 1, 2], enabled: vec![0] };
        assert_eq!(PetCommands::parse(&mut Reader::new(&body(|w| commands.write(w)))).unwrap(), commands);
        let level = body(|w| {
            w.int(4).int(3).int(7);
        });
        assert_eq!(PetLevelUpdate::parse(&mut Reader::new(&level)).unwrap(), PetLevelUpdate { room_index: 4, pet_id: 3, level: 7 });
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        MountPet { pet_id: 3, mount: false }.write(&mut w);
        w.finish();
        assert_eq!(&out[6..], &[0, 0, 0, 3, 0]);
    }
}
