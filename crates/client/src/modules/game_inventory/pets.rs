use proto::messages::{PetData, PetInventoryFragment};

use crate::search::fuzzy::{Query, keep_best};

pub const MONSTERPLANT: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Location {
    #[default]
    Anywhere,
    Inventory,
    Room,
}

impl Location {
    pub const ALL: [Self; 3] = [Self::Anywhere, Self::Inventory, Self::Room];

    pub fn label(self, texts: impl Fn(&str) -> Option<String>) -> String {
        let (key, default) = match self {
            Self::Anywhere => ("inventory.placement.option.anywhere", "Any location"),
            Self::Inventory => ("inventory.pets.ininventory", "In inventory"),
            Self::Room => ("inventory.pets.inroom", "In room"),
        };
        texts(key).unwrap_or_else(|| default.to_string())
    }
}

pub fn type_label(type_id: i32, texts: impl Fn(&str) -> Option<String>) -> String {
    let key = format!("pet.type.{type_id}");
    texts(&key).unwrap_or(key)
}

#[derive(Default)]
pub struct Pets {
    pub pets: Vec<PetData>,
    fragments: Vec<Option<Vec<PetData>>>,
    pub loaded: bool,
    pub pending: bool,
    pub queued: bool,
    pub selected: Option<i32>,
    pub type_filter: Option<i32>,
    pub rarity_filter: Option<i32>,
    pub location: Location,
    pub text: String,
    pub pressed: Option<i32>,
}

impl Pets {
    pub fn request(&mut self) -> bool {
        if self.pending {
            self.queued = true;
            return false;
        }
        self.pending = true;
        true
    }

    pub fn add_fragment(&mut self, fragment: PetInventoryFragment) -> Option<Vec<PetData>> {
        let total = fragment.total.max(1) as usize;
        if self.fragments.len() != total {
            self.fragments = vec![None; total];
        }
        if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
            *slot = Some(fragment.pets);
        }
        if !self.fragments.iter().all(Option::is_some) {
            return None;
        }
        Some(std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect())
    }

    pub fn update(&mut self, list: Vec<PetData>) -> bool {
        self.pending = false;
        if self.queued {
            self.queued = false;
            return true;
        }
        self.pets.retain(|p| list.iter().any(|n| n.id == p.id));
        for pet in list {
            self.upsert(pet);
        }
        self.loaded = true;
        self.fix_selection();
        false
    }

    pub fn upsert(&mut self, pet: PetData) {
        match self.pets.iter_mut().find(|p| p.id == pet.id) {
            Some(existing) => *existing = pet,
            None => self.pets.push(pet),
        }
    }

    pub fn add(&mut self, pet: PetData) {
        self.upsert(pet);
        if self.pending {
            self.queued = true;
        }
        self.fix_selection();
    }

    pub fn leave(&mut self, id: i32) {
        self.pets.retain(|pet| pet.id != id);
        self.queued |= self.pending;
        self.fix_selection();
    }

    pub fn get(&self, id: i32) -> Option<&PetData> {
        self.pets.iter().find(|p| p.id == id)
    }

    pub fn rarity(&self, id: i32) -> Option<i32> {
        self.pets.iter().find(|pet| pet.id == id).map(|pet| pet.rarity_level).filter(|level| *level >= 0)
    }

    pub fn selected_pet(&self) -> Option<&PetData> {
        self.selected.and_then(|id| self.get(id))
    }

    pub fn type_ids(&self) -> Vec<Option<i32>> {
        let mut ids: Vec<i32> = Vec::new();
        for p in &self.pets {
            if !ids.contains(&p.type_id()) {
                ids.push(p.type_id());
            }
        }
        ids.sort_unstable();
        std::iter::once(None).chain(ids.into_iter().map(Some)).collect()
    }

    pub fn rarity_ids(&self) -> Vec<Option<i32>> {
        let mut ids: Vec<i32> = Vec::new();
        for p in self.pets.iter().filter(|p| p.type_id() == MONSTERPLANT && p.rarity_level >= 0) {
            if !ids.contains(&p.rarity_level) {
                ids.push(p.rarity_level);
            }
        }
        ids.sort_unstable();
        std::iter::once(None).chain(ids.into_iter().map(Some)).collect()
    }

    pub fn rarity_enabled(&self) -> bool {
        self.type_filter == Some(MONSTERPLANT)
    }

    pub fn sync_filters(&mut self) {
        if !self.type_ids().contains(&self.type_filter) {
            self.type_filter = None;
        }
        if !self.rarity_ids().contains(&self.rarity_filter) {
            self.rarity_filter = None;
        }
    }

    fn allows(&self, pet: &PetData) -> bool {
        let location = match self.location {
            Location::Anywhere => true,
            Location::Inventory => pet.room.is_none(),
            Location::Room => pet.room.is_some(),
        };
        let kind = self.type_filter.is_none_or(|t| t == pet.type_id());
        let rarity = !self.rarity_enabled() || self.rarity_filter.is_none_or(|r| r == pet.rarity_level);
        location && kind && rarity
    }

    pub fn visible(&self, texts: &impl Fn(&str) -> Option<String>) -> Vec<i32> {
        let mut query = Query::new(&self.text);
        let mut found: Vec<_> = self
            .pets
            .iter()
            .filter(|pet| self.allows(pet))
            .filter_map(|pet| Some((query.find(&pet.name).into_iter().chain(query.find(&type_label(pet.type_id(), texts))).min()?, pet.id)))
            .collect();
        keep_best(&mut found);
        found.into_iter().map(|(_, id)| id).collect()
    }

    pub fn fix_selection(&mut self) {
        if self.selected.is_none_or(|id| self.get(id).is_none()) {
            self.selected = self.pets.first().map(|p| p.id);
        }
    }

    pub fn fix_visible_selection(&mut self, visible: &[i32]) {
        if self.selected.is_none_or(|id| !visible.contains(&id)) {
            self.selected = visible.first().copied();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{PetFigure, PetRoom};

    fn pet(id: i32, name: &str, type_id: i32, rarity: i32, room: bool) -> PetData {
        PetData {
            id,
            name: name.into(),
            figure: PetFigure { type_id, palette_id: 0, color: "FFFFFF".into(), breed_id: 0, custom_parts: Vec::new() },
            level: 2,
            rarity_level: rarity,
            room: room.then(|| PetRoom { id: 9, name: String::new(), description: String::new() }),
        }
    }

    fn texts(key: &str) -> Option<String> {
        (key == "pet.type.0").then(|| "Dog".to_string())
    }

    #[test]
    fn filters_by_location_type_rarity_and_text() {
        let mut pets = Pets::default();
        pets.update(vec![pet(1, "Rex", 0, -1, false), pet(2, "Fern", MONSTERPLANT, 3, true), pet(3, "Ivy", MONSTERPLANT, 1, false)]);
        assert_eq!(pets.type_ids(), [None, Some(0), Some(MONSTERPLANT)]);
        assert_eq!(pets.rarity_ids(), [None, Some(1), Some(3)]);
        pets.location = Location::Room;
        assert_eq!(pets.visible(&texts), [2]);
        pets.location = Location::Anywhere;
        pets.rarity_filter = Some(1);
        assert_eq!(pets.visible(&texts), [1, 2, 3]);
        pets.type_filter = Some(MONSTERPLANT);
        assert_eq!(pets.visible(&texts), [3]);
        pets.type_filter = None;
        pets.text = "dO".into();
        assert_eq!(pets.visible(&texts), [1]);
        pets.text = "fren".into();
        assert_eq!(pets.visible(&texts), [2]);
    }

    #[test]
    fn queued_refresh_skips_the_stale_list() {
        let mut pets = Pets::default();
        assert!(pets.request());
        assert!(!pets.request());
        assert!(pets.update(vec![pet(1, "Rex", 0, -1, false)]));
        assert!(pets.pets.is_empty());
        assert!(pets.request());
        assert!(!pets.update(vec![pet(1, "Rex", 0, -1, false)]));
        assert_eq!(pets.selected, Some(1));
    }
}
