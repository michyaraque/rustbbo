use proto::messages::{HabbiconCollection, HabbiconData, HabbiconState};

use crate::habbicons::Library;
use crate::habbicons::sections::{localized, seeded_color};

const FALLBACK_COLLECTION: &str = "Habbicon Collection";
const FALLBACK_NAME: &str = "Habbicon";
const FAVOURITES_ID: &str = "favourited";
const FAVOURITES_TITLE: &str = "${habbicons.favourites.title}";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    pub habbicon_id: i32,
    pub collection_id: i32,
    pub collection_title: String,
    pub name: String,
    pub state: HabbiconState,
    pub owned: bool,
    pub favorite: bool,
    pub claimable: bool,
    pub purchasable: bool,
    pub is_reward: bool,
    pub price_credits: i32,
    pub price_activity_points: i32,
    pub activity_point_type: i32,
    pub color: u32,
}

impl Entry {
    pub fn has_price(&self) -> bool {
        self.price_credits > 0 || self.price_activity_points > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupMode {
    Claim,
    Purchase,
    AddFavorite,
    RemoveFavorite,
    Info,
}

impl PopupMode {
    pub fn resolve(entry: &Entry) -> Self {
        if entry.favorite {
            Self::RemoveFavorite
        } else if entry.owned {
            Self::AddFavorite
        } else if entry.claimable {
            Self::Claim
        } else if entry.is_reward || !entry.purchasable {
            Self::Info
        } else {
            Self::Purchase
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SetModel {
    pub id: String,
    pub collection_id: i32,
    pub name: String,
    pub title: String,
    pub description: String,
    pub habbicons: Vec<Entry>,
    pub reward: Option<Entry>,
    pub completed: i32,
    pub total: i32,
    pub price_credits: i32,
    pub price_activity_points: i32,
    pub activity_point_type: i32,
    pub can_buy: bool,
}

impl SetModel {
    pub fn complete(&self) -> bool {
        self.total > 0 && self.completed >= self.total
    }

    pub fn progress(&self) -> f64 {
        if self.total <= 0 { 0.0 } else { (self.completed as f64 / self.total as f64).clamp(0.0, 1.0) }
    }

    fn update_progress(&mut self) {
        self.total = self.habbicons.iter().filter(|e| !e.is_reward).count() as i32;
        self.completed = self.habbicons.iter().filter(|e| !e.is_reward && (e.owned || e.claimable)).count() as i32;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub owned: i32,
    pub completed_sets: i32,
    pub collected: i32,
    pub total: i32,
}

impl Stats {
    pub fn progress(&self) -> f64 {
        if self.total <= 0 { 0.0 } else { (self.collected as f64 / self.total as f64).clamp(0.0, 1.0) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Album {
    pub sets: Vec<SetModel>,
    pub trays: Vec<SetModel>,
    pub favourites: Vec<SetModel>,
    pub stats: Stats,
}

pub struct Naming<'a, T: Fn(&str) -> Option<String>> {
    pub library: &'a Library,
    pub texts: &'a T,
}

impl<T: Fn(&str) -> Option<String>> Naming<'_, T> {
    fn collection_title(&self, c: &HabbiconCollection) -> String {
        if c.name.is_empty() {
            return FALLBACK_COLLECTION.into();
        }
        localized(self.texts, &format!("habbicon_collection_{}_name", c.name.to_lowercase()), &c.name)
    }

    fn collection_description(&self, c: &HabbiconCollection) -> String {
        if c.name.is_empty() {
            return String::new();
        }
        localized(self.texts, &format!("habbicon_collection_{}_description", c.name.to_lowercase()), &format!("{} set description", c.name))
    }

    fn habbicon_name(&self, id: i32, name: Option<&str>) -> String {
        let key = self.library.name_key(id).filter(|k| !k.is_empty()).or(name).unwrap_or_default();
        if key.is_empty() {
            return FALLBACK_NAME.into();
        }
        let fallback = name.filter(|n| !n.is_empty()).unwrap_or(FALLBACK_NAME);
        localized(self.texts, &format!("habbicon_{}_name", key.to_lowercase()), fallback)
    }
}

fn entry(naming: &Naming<impl Fn(&str) -> Option<String>>, data: &HabbiconData, set: &SetModel) -> Entry {
    let favorite = data.state == HabbiconState::Favourited;
    let owned = favorite || data.state == HabbiconState::Owned;
    let mut e = Entry {
        habbicon_id: data.habbicon_id,
        collection_id: data.collection_id,
        collection_title: set.title.clone(),
        name: naming.habbicon_name(data.habbicon_id, Some(&data.name)),
        state: data.state,
        owned,
        favorite,
        claimable: data.state == HabbiconState::Claimable,
        purchasable: false,
        is_reward: false,
        price_credits: data.price_credits,
        price_activity_points: data.price_activity_points,
        activity_point_type: data.activity_point_type,
        color: seeded_color(data.habbicon_id.wrapping_mul(37).wrapping_add(data.collection_id.wrapping_mul(11))),
    };
    e.purchasable = e.state == HabbiconState::NotOwned && e.has_price();
    e
}

fn reward(naming: &Naming<impl Fn(&str) -> Option<String>>, c: &HabbiconCollection, set: &SetModel) -> Option<Entry> {
    if c.reward_habbicon_id <= 0 {
        return None;
    }
    let state = c.reward_state;
    let favorite = state == HabbiconState::Favourited;
    Some(Entry {
        habbicon_id: c.reward_habbicon_id,
        collection_id: c.collection_id,
        collection_title: set.title.clone(),
        name: naming.habbicon_name(c.reward_habbicon_id, None),
        state,
        owned: favorite || state == HabbiconState::Owned,
        favorite,
        claimable: state == HabbiconState::Claimable,
        purchasable: false,
        is_reward: true,
        price_credits: 0,
        price_activity_points: 0,
        activity_point_type: c.activity_point_type,
        color: seeded_color(c.reward_habbicon_id.wrapping_mul(37).wrapping_add(c.collection_id.wrapping_mul(11))),
    })
}

fn group(set: &SetModel, habbicons: Vec<Entry>) -> SetModel {
    SetModel { habbicons, reward: None, ..set.clone() }
}

impl Album {
    pub fn build(collections: &[HabbiconCollection], naming: &Naming<impl Fn(&str) -> Option<String>>) -> Self {
        let mut album = Self::default();
        for c in collections {
            let mut set = SetModel {
                id: format!("collection_{}", c.collection_id),
                collection_id: c.collection_id,
                name: c.name.clone(),
                title: naming.collection_title(c),
                description: naming.collection_description(c),
                price_credits: c.price_credits,
                price_activity_points: c.price_activity_points,
                activity_point_type: c.activity_point_type,
                ..SetModel::default()
            };
            set.habbicons = c.habbicons.iter().map(|h| entry(naming, h, &set)).collect();
            set.reward = reward(naming, c, &set);
            set.can_buy = (c.price_credits > 0 || c.price_activity_points > 0) && !c.completed;
            set.update_progress();
            album.sets.push(set);
        }
        for set in &album.sets {
            album.stats.total += set.total;
            album.stats.collected += set.completed;
            if set.complete() {
                album.stats.completed_sets += 1;
            }
            album.stats.owned += set.habbicons.iter().filter(|e| e.owned).count() as i32;
            if let Some(r) = &set.reward {
                album.stats.total += 1;
                if r.owned {
                    album.stats.collected += 1;
                    album.stats.owned += 1;
                }
            }
        }
        for set in &album.sets {
            let mut owned: Vec<Entry> = set.habbicons.iter().filter(|e| e.owned).cloned().collect();
            owned.extend(set.reward.iter().filter(|r| r.owned).cloned());
            if !owned.is_empty() {
                album.trays.push(group(set, owned));
            }
        }
        let favourites: Vec<Entry> = album
            .sets
            .iter()
            .flat_map(|s| s.habbicons.iter().filter(|e| e.favorite).chain(s.reward.iter().filter(|r| r.favorite)))
            .cloned()
            .collect();
        if !favourites.is_empty() {
            album.favourites.push(SetModel {
                id: FAVOURITES_ID.into(),
                name: FAVOURITES_ID.into(),
                title: FAVOURITES_TITLE.into(),
                habbicons: favourites,
                ..SetModel::default()
            });
        }
        album
    }

    pub fn set(&self, collection_id: i32) -> Option<&SetModel> {
        self.sets.iter().find(|s| s.collection_id == collection_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(id: i32, state: HabbiconState, credits: i32) -> HabbiconData {
        HabbiconData { habbicon_id: id, collection_id: 2, state, price_credits: credits, name: format!("n{id}"), ..HabbiconData::default() }
    }

    #[test]
    fn album_counts_progress_rewards_and_trays() {
        let collections = vec![HabbiconCollection {
            collection_id: 2,
            name: "Demo".into(),
            reward_habbicon_id: 9,
            reward_state: HabbiconState::Owned,
            price_credits: 5,
            habbicons: vec![data(1, HabbiconState::Favourited, 3), data(2, HabbiconState::Claimable, 3), data(3, HabbiconState::NotOwned, 0)],
            ..HabbiconCollection::default()
        }];
        let texts = |_: &str| None;
        let library = Library::default();
        let album = Album::build(&collections, &Naming { library: &library, texts: &texts });
        let set = &album.sets[0];
        assert_eq!((set.completed, set.total, set.can_buy), (2, 3, true));
        assert_eq!(set.title, "Demo");
        assert_eq!(set.description, "Demo set description");
        assert_eq!(album.stats, Stats { owned: 2, completed_sets: 0, collected: 3, total: 4 });
        assert_eq!(album.trays[0].habbicons.iter().map(|e| e.habbicon_id).collect::<Vec<_>>(), vec![1, 9]);
        assert_eq!(album.favourites[0].habbicons.len(), 1);
        assert!(!set.habbicons[2].purchasable);
        assert_eq!(PopupMode::resolve(&set.habbicons[0]), PopupMode::RemoveFavorite);
        assert_eq!(PopupMode::resolve(&set.habbicons[1]), PopupMode::Claim);
        assert_eq!(PopupMode::resolve(&set.habbicons[2]), PopupMode::Info);
        assert_eq!(set.habbicons[0].name, "n1");
    }
}
