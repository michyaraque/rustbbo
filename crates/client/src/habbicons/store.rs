use ahash::AHashMap;
use proto::messages::{HabbiconCollection, HabbiconData, HabbiconShopData, HabbiconState, UserHabbicon, UserHabbicons};

pub const RECENT_LIMIT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Revisions {
    pub owned: u32,
    pub shop: u32,
    pub recent: u32,
    pub unseen: u32,
}

#[derive(Debug, Default)]
pub struct Store {
    owned: Vec<UserHabbicon>,
    unseen: Vec<i32>,
    recent: Vec<i32>,
    shop: Vec<HabbiconCollection>,
    extra: AHashMap<i32, HabbiconData>,
    loaded_owned: bool,
    loaded_shop: bool,
    shop_requested: bool,
    pending_purchase: bool,
    revisions: Revisions,
}

fn bump(value: &mut u32) {
    *value = value.wrapping_add(1);
}

fn claimed_transition(from: HabbiconState, to: HabbiconState) -> bool {
    from == HabbiconState::Claimable && to.is_owned()
}

fn collection_completed(collection: &HabbiconCollection) -> bool {
    !collection.habbicons.is_empty() && collection.habbicons.iter().all(|h| h.state.is_stored())
}

impl Store {
    pub fn revisions(&self) -> Revisions {
        self.revisions
    }

    pub fn owned(&self) -> &[UserHabbicon] {
        &self.owned
    }

    pub fn recent(&self) -> &[i32] {
        &self.recent
    }

    pub fn collections(&self) -> &[HabbiconCollection] {
        &self.shop
    }

    pub fn loaded_owned(&self) -> bool {
        self.loaded_owned
    }

    pub fn loaded_shop(&self) -> bool {
        self.loaded_shop
    }

    pub fn unseen_count(&self) -> usize {
        self.unseen.len()
    }

    pub fn is_unseen(&self, id: i32) -> bool {
        self.unseen.contains(&id)
    }

    pub fn owned_habbicon(&self, id: i32) -> Option<&UserHabbicon> {
        self.owned.iter().find(|h| h.habbicon_id == id)
    }

    pub fn shop_item(&self, id: i32) -> Option<&HabbiconData> {
        self.shop.iter().flat_map(|c| &c.habbicons).find(|h| h.habbicon_id == id).or_else(|| self.extra.get(&id))
    }

    pub fn collection(&self, id: i32) -> Option<&HabbiconCollection> {
        self.shop.iter().find(|c| c.collection_id == id)
    }

    fn mark_unseen(&mut self, id: i32, fresh: &mut Vec<i32>) {
        if !self.unseen.contains(&id) {
            self.unseen.push(id);
            bump(&mut self.revisions.unseen);
        }
        fresh.push(id);
    }

    pub fn user_habbicons(&mut self, message: UserHabbicons) -> Vec<i32> {
        let mut fresh = Vec::new();
        let loaded = self.loaded_owned;
        let previous = std::mem::take(&mut self.owned);
        for habbicon in message.habbicons {
            let before = previous.iter().find(|h| h.habbicon_id == habbicon.habbicon_id).map(|h| h.state);
            match self.owned.iter_mut().find(|h| h.habbicon_id == habbicon.habbicon_id) {
                Some(slot) => *slot = habbicon,
                None => self.owned.push(habbicon),
            }
            if loaded && habbicon.state.is_stored() && before.is_none_or(|b| claimed_transition(b, habbicon.state)) {
                self.mark_unseen(habbicon.habbicon_id, &mut fresh);
            }
        }
        self.recent = message.recent;
        self.loaded_owned = true;
        bump(&mut self.revisions.owned);
        bump(&mut self.revisions.shop);
        fresh
    }

    pub fn status_changed(&mut self, id: i32, state: HabbiconState) -> Vec<i32> {
        let mut fresh = Vec::new();
        if state.is_stored() {
            let before = match self.owned.iter_mut().find(|h| h.habbicon_id == id) {
                Some(slot) => {
                    let before = slot.state;
                    slot.state = state;
                    before
                }
                None => {
                    self.owned.push(UserHabbicon { habbicon_id: id, state });
                    self.mark_unseen(id, &mut fresh);
                    HabbiconState::NotOwned
                }
            };
            if claimed_transition(before, state) {
                self.mark_unseen(id, &mut fresh);
            }
        } else {
            self.owned.retain(|h| h.habbicon_id != id);
        }
        self.update_cached_state(id, state, None);
        bump(&mut self.revisions.owned);
        bump(&mut self.revisions.shop);
        fresh
    }

    pub fn shop_data(&mut self, data: HabbiconShopData) {
        self.shop = data.collections;
        self.extra.clear();
        self.loaded_shop = true;
        self.shop_requested = false;
        bump(&mut self.revisions.shop);
    }

    pub fn info(&mut self, data: HabbiconData) {
        let (id, state) = (data.habbicon_id, data.state);
        self.update_cached_state(id, state, Some(data));
        bump(&mut self.revisions.shop);
    }

    pub fn request_shop_data(&mut self, force: bool) -> bool {
        if self.loaded_shop && !force {
            bump(&mut self.revisions.shop);
            return false;
        }
        if self.shop_requested {
            return false;
        }
        self.shop_requested = true;
        true
    }

    pub fn note_used(&mut self, id: i32) {
        if id <= 0 {
            return;
        }
        self.recent.retain(|r| *r != id);
        self.recent.insert(0, id);
        self.recent.truncate(RECENT_LIMIT);
        bump(&mut self.revisions.recent);
    }

    pub fn remove_unseen(&mut self, id: i32) {
        let before = self.unseen.len();
        self.unseen.retain(|u| *u != id);
        if self.unseen.len() != before {
            bump(&mut self.revisions.unseen);
        }
    }

    pub fn reset_unseen(&mut self) {
        if !self.unseen.is_empty() {
            self.unseen.clear();
            bump(&mut self.revisions.unseen);
        }
    }

    pub fn begin_purchase(&mut self) {
        self.pending_purchase = true;
    }

    pub fn settle_purchase(&mut self) -> bool {
        std::mem::take(&mut self.pending_purchase)
    }

    pub fn assets_loaded(&mut self) {
        bump(&mut self.revisions.owned);
        bump(&mut self.revisions.shop);
    }

    fn update_cached_state(&mut self, id: i32, state: HabbiconState, data: Option<HabbiconData>) {
        if let Some(collection) = self.shop.iter_mut().find(|c| c.reward_habbicon_id == id) {
            collection.reward_state = state;
            return;
        }
        let in_shop = self.shop.iter().any(|c| c.habbicons.iter().any(|h| h.habbicon_id == id));
        let mut entry = match data {
            Some(data) => data,
            None if in_shop => match self.shop_item(id) {
                Some(found) => found.clone(),
                None => return,
            },
            None => match self.extra.get(&id) {
                Some(found) => found.clone(),
                None => return,
            },
        };
        entry.state = state;
        let collection_id = entry.collection_id;
        let mut placed = false;
        if let Some(collection) = self.shop.iter_mut().find(|c| c.collection_id == collection_id) {
            if let Some(slot) = collection.habbicons.iter_mut().find(|h| h.habbicon_id == id) {
                *slot = entry.clone();
                placed = true;
            }
            collection.completed = collection_completed(collection);
            if collection.completed {
                let reward = collection.reward_habbicon_id;
                if reward > 0 && !collection.reward_state.is_owned() {
                    collection.reward_state = HabbiconState::Claimable;
                    match self.owned.iter_mut().find(|h| h.habbicon_id == reward) {
                        Some(slot) => slot.state = HabbiconState::Claimable,
                        None => self.owned.push(UserHabbicon { habbicon_id: reward, state: HabbiconState::Claimable }),
                    }
                }
            }
        }
        if !placed {
            for collection in self.shop.iter_mut() {
                if let Some(slot) = collection.habbicons.iter_mut().find(|h| h.habbicon_id == id) {
                    slot.state = state;
                    placed = true;
                }
            }
        }
        if placed {
            self.extra.remove(&id);
        } else {
            self.extra.insert(id, entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(id: i32, collection: i32, state: HabbiconState) -> HabbiconData {
        HabbiconData { habbicon_id: id, collection_id: collection, state, price_credits: 2, ..HabbiconData::default() }
    }

    fn shop() -> HabbiconShopData {
        HabbiconShopData {
            collections: vec![HabbiconCollection {
                collection_id: 1,
                name: "demo".into(),
                reward_habbicon_id: 99,
                reward_state: HabbiconState::Reward,
                habbicons: vec![data(10, 1, HabbiconState::Owned), data(11, 1, HabbiconState::NotOwned)],
                ..HabbiconCollection::default()
            }],
        }
    }

    #[test]
    fn only_later_owned_updates_count_as_new() {
        let mut store = Store::default();
        let first = UserHabbicons { habbicons: vec![UserHabbicon { habbicon_id: 1, state: HabbiconState::Owned }], recent: vec![1] };
        assert!(store.user_habbicons(first).is_empty());
        let second = UserHabbicons {
            habbicons: vec![
                UserHabbicon { habbicon_id: 1, state: HabbiconState::Owned },
                UserHabbicon { habbicon_id: 2, state: HabbiconState::Favourited },
            ],
            recent: vec![],
        };
        assert_eq!(store.user_habbicons(second), vec![2]);
        assert_eq!((store.unseen_count(), store.recent().len()), (1, 0));
    }

    #[test]
    fn owning_the_last_entry_makes_the_reward_claimable() {
        let mut store = Store::default();
        store.shop_data(shop());
        assert_eq!(store.status_changed(11, HabbiconState::Owned), vec![11]);
        let collection = store.collection(1).unwrap();
        assert!(collection.completed);
        assert_eq!(collection.reward_state, HabbiconState::Claimable);
        assert_eq!(store.owned_habbicon(99).map(|h| h.state), Some(HabbiconState::Claimable));
        assert_eq!(store.status_changed(99, HabbiconState::Owned), vec![99]);
        assert_eq!(store.collection(1).unwrap().reward_state, HabbiconState::Owned);
    }

    #[test]
    fn recent_moves_to_front_and_is_capped() {
        let mut store = Store::default();
        for id in 1..=12 {
            store.note_used(id);
        }
        store.note_used(5);
        assert_eq!(store.recent()[..3], [5, 12, 11]);
        assert_eq!(store.recent().len(), RECENT_LIMIT);
    }

    #[test]
    fn info_for_unknown_entries_is_kept_aside() {
        let mut store = Store::default();
        store.shop_data(shop());
        store.info(data(50, 7, HabbiconState::NotOwned));
        assert_eq!(store.shop_item(50).map(|h| h.collection_id), Some(7));
        store.info(data(11, 1, HabbiconState::Owned));
        assert_eq!(store.shop_item(11).map(|h| h.state), Some(HabbiconState::Owned));
        assert!(store.request_shop_data(true));
        assert!(!store.request_shop_data(true));
    }
}
