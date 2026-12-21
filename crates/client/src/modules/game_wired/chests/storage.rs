use proto::messages::{ChestStorage, StuffData};

pub const POSTER: i32 = 6;
pub const MONSTERPLANT_SEED: i32 = 19;
const RARITY: &str = "rarity";

pub struct Group {
    pub key: u32,
    pub items: Vec<ChestStorage>,
}

impl Group {
    pub fn sample(&self) -> &ChestStorage {
        &self.items[0]
    }
}

fn rarity(data: &StuffData) -> Option<&str> {
    data.values.get(RARITY)
}

#[derive(Default)]
pub struct Storages {
    groups: Vec<Group>,
    selected: Option<u32>,
    next_key: u32,
}

impl Storages {
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn count(&self) -> usize {
        self.groups.iter().map(|g| g.items.len()).sum()
    }

    pub fn selected(&self) -> Option<&Group> {
        self.groups.iter().find(|g| Some(g.key) == self.selected)
    }

    pub fn select(&mut self, key: u32) {
        self.selected = Some(key);
    }

    fn matching(&mut self, storage: &ChestStorage) -> Option<&mut Group> {
        if storage.data.unique_serial.is_some_and(|(serial, _)| serial > 0) {
            return None;
        }
        let seed = storage.special_type == MONSTERPLANT_SEED;
        self.groups
            .iter_mut()
            .filter(|g| g.sample().item_type == storage.item_type)
            .find(|g| !seed || rarity(&g.sample().data) == rarity(&storage.data))
    }

    fn add(&mut self, storage: ChestStorage) {
        if let Some(group) = self.matching(&storage) {
            group.items.push(storage);
            return;
        }
        self.groups.push(Group { key: self.next_key, items: vec![storage] });
        self.next_key += 1;
    }

    fn select_first(&mut self) {
        if self.selected().is_none() {
            self.selected = self.groups.first().map(|g| g.key);
        }
    }

    pub fn initialize(&mut self, storages: Vec<ChestStorage>) {
        self.groups.clear();
        self.selected = None;
        for storage in storages {
            self.add(storage);
        }
        self.select_first();
    }

    pub fn update(&mut self, removed: &[i32], added: Vec<ChestStorage>) {
        for group in &mut self.groups {
            group.items.retain(|s| !removed.contains(&s.id));
        }
        self.groups.retain(|g| !g.items.is_empty());
        for storage in added {
            if !self.groups.iter().flat_map(|g| &g.items).any(|s| s.id == storage.id) {
                self.add(storage);
            }
        }
        self.select_first();
    }
}

pub fn matches(name: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    query.to_lowercase().split(' ').all(|word| name.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::ChestItemType;

    fn storage(id: i32, type_id: i32) -> ChestStorage {
        ChestStorage {
            id,
            lock_state: 0,
            transaction_id: 0,
            item_type: ChestItemType { is_wall_item: false, type_id, legacy_poster_id: String::new() },
            groupable: true,
            special_type: 1,
            data: StuffData::default(),
            extra: 0,
        }
    }

    fn sizes(s: &Storages) -> Vec<(i32, usize)> {
        s.groups().iter().map(|g| (g.sample().item_type.type_id, g.items.len())).collect()
    }

    #[test]
    fn items_stack_by_type_and_limited_ones_stay_alone() {
        let mut limited = storage(3, 7);
        limited.data.unique_serial = Some((4, 100));
        let mut storages = Storages::default();
        storages.initialize(vec![storage(1, 7), storage(2, 8), limited, storage(4, 7)]);
        assert_eq!(sizes(&storages), [(7, 2), (8, 1), (7, 1)]);
        assert_eq!((storages.count(), storages.selected().map(|g| g.key)), (4, Some(0)));
    }

    #[test]
    fn emptying_the_selected_stack_selects_the_first_one() {
        let mut storages = Storages::default();
        storages.initialize(vec![storage(1, 7), storage(2, 8), storage(3, 9)]);
        storages.select(1);
        storages.update(&[2], vec![storage(3, 9), storage(5, 10)]);
        assert_eq!(sizes(&storages), [(7, 1), (9, 1), (10, 1)]);
        assert_eq!(storages.selected().map(|g| g.sample().item_type.type_id), Some(7));
    }

    #[test]
    fn a_search_needs_every_word() {
        assert!(matches("Red Norja Chair", "chair red"));
        assert!(!matches("Red Norja Chair", "chair blue"));
        assert!(matches("Red Norja Chair", ""));
    }
}
