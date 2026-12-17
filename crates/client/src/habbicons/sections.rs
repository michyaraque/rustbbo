use proto::messages::HabbiconState;

use super::library::Library;
use super::store::Store;

const FAVORITES_KEY: &str = "habbicons.favourites.title";
const FAVORITES: &str = "Favorites";
const RECENT_KEY: &str = "habbicon.recently.used";
const RECENT: &str = "Recently used";
const SEARCH_KEY: &str = "habbicon.search.results";
const SEARCH: &str = "Search results";
const FALLBACK_NAME: &str = "Habbicon";
const FALLBACK_COLLECTION: &str = "Habbicons";
const SEEDED_COLORS: [u32; 6] = [16371247, 15964719, 15695663, 9358143, 5095656, 12813557];

pub fn seeded_color(seed: i32) -> u32 {
    SEEDED_COLORS[seed.rem_euclid(6) as usize]
}

pub fn localized(texts: &impl Fn(&str) -> Option<String>, key: &str, fallback: &str) -> String {
    texts(key).filter(|t| !t.is_empty()).unwrap_or_else(|| fallback.to_string())
}

pub fn display_name(library: &Library, texts: &impl Fn(&str) -> Option<String>, id: i32) -> String {
    match library.name_key(id).filter(|k| !k.is_empty()) {
        Some(key) => localized(texts, &format!("habbicon_{key}_name"), key),
        None => FALLBACK_NAME.to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: i32,
    pub name: String,
    pub search: String,
    pub favorite: bool,
    pub color: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    Favorites,
    Recent,
    Collection(i32),
    Search,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub kind: SectionKind,
    pub title: String,
    pub entries: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct Sections {
    pub entries: Vec<Entry>,
    presets: Vec<Section>,
    recent_title: String,
    search_title: String,
}

fn sort(entries: &[Entry], indexes: &mut [usize]) {
    indexes.sort_by(|&a, &b| {
        let (a, b) = (&entries[a], &entries[b]);
        b.favorite.cmp(&a.favorite).then_with(|| a.name.cmp(&b.name)).then_with(|| a.id.cmp(&b.id))
    });
}

impl Sections {
    pub fn build(store: &Store, library: &Library, recent: &[i32], texts: &impl Fn(&str) -> Option<String>) -> Self {
        let mut entries = Vec::new();
        for owned in store.owned() {
            if !owned.state.is_owned() {
                continue;
            }
            let name = display_name(library, texts, owned.habbicon_id);
            entries.push(Entry {
                id: owned.habbicon_id,
                search: name.to_lowercase(),
                name,
                favorite: owned.state == HabbiconState::Favourited,
                color: seeded_color(owned.habbicon_id.wrapping_mul(37)),
            });
        }
        let mut sections = Self {
            entries,
            presets: Vec::new(),
            recent_title: localized(texts, RECENT_KEY, RECENT),
            search_title: localized(texts, SEARCH_KEY, SEARCH),
        };
        let mut favorites: Vec<usize> = (0..sections.entries.len()).filter(|&i| sections.entries[i].favorite).collect();
        sort(&sections.entries, &mut favorites);
        if !favorites.is_empty() {
            sections.presets.push(Section { kind: SectionKind::Favorites, title: localized(texts, FAVORITES_KEY, FAVORITES), entries: favorites });
        }
        sections.set_recent(recent);
        if store.loaded_shop() {
            for collection in store.collections() {
                let mut list: Vec<usize> = collection.habbicons.iter().filter_map(|h| sections.index(h.habbicon_id)).collect();
                if collection.reward_habbicon_id > 0
                    && let Some(i) = sections.index(collection.reward_habbicon_id)
                {
                    list.push(i);
                }
                if list.is_empty() {
                    continue;
                }
                let title = if collection.name.is_empty() {
                    FALLBACK_COLLECTION.to_string()
                } else {
                    localized(texts, &format!("habbicon_collection_{}_name", collection.name), &collection.name)
                };
                sections.presets.push(Section { kind: SectionKind::Collection(collection.collection_id), title, entries: list });
            }
        }
        sections
    }

    fn index(&self, id: i32) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    pub fn set_recent(&mut self, recent: &[i32]) -> bool {
        let list: Vec<usize> = recent.iter().filter_map(|&id| self.index(id)).collect();
        let at = self.presets.iter().position(|s| s.kind == SectionKind::Recent);
        match (at, list.is_empty()) {
            (Some(i), _) if self.presets[i].entries == list => false,
            (Some(i), true) => {
                self.presets.remove(i);
                true
            }
            (None, true) => false,
            (Some(i), false) => {
                self.presets[i].entries = list;
                true
            }
            (None, false) => {
                let insert = usize::from(self.presets.first().is_some_and(|s| s.kind == SectionKind::Favorites));
                self.presets.insert(insert, Section { kind: SectionKind::Recent, title: self.recent_title.clone(), entries: list });
                true
            }
        }
    }

    pub fn visible(&self, query: &str) -> Vec<Section> {
        if query.is_empty() {
            return self.presets.clone();
        }
        let mut found: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].search.contains(query)).collect();
        sort(&self.entries, &mut found);
        if found.is_empty() {
            return Vec::new();
        }
        vec![Section { kind: SectionKind::Search, title: self.search_title.clone(), entries: found }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{HabbiconCollection, HabbiconData, HabbiconShopData, UserHabbicon, UserHabbicons};

    fn store() -> Store {
        let mut store = Store::default();
        let owned = |id, state| UserHabbicon { habbicon_id: id, state };
        store.user_habbicons(UserHabbicons {
            habbicons: vec![owned(3, HabbiconState::Owned), owned(1, HabbiconState::Favourited), owned(2, HabbiconState::Claimable)],
            recent: vec![],
        });
        let entry = |id| HabbiconData { habbicon_id: id, collection_id: 5, ..HabbiconData::default() };
        store.shop_data(HabbiconShopData {
            collections: vec![HabbiconCollection {
                collection_id: 5,
                name: "demo".into(),
                reward_habbicon_id: 1,
                habbicons: vec![entry(3), entry(2)],
                ..HabbiconCollection::default()
            }],
        });
        store
    }

    #[test]
    fn sections_list_favorites_recent_then_collections() {
        let texts = |_: &str| None;
        let sections = Sections::build(&store(), &Library::default(), &[3, 9], &texts);
        let shown = sections.visible("");
        let kinds: Vec<SectionKind> = shown.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, vec![SectionKind::Favorites, SectionKind::Recent, SectionKind::Collection(5)]);
        let ids = |s: &Section| s.entries.iter().map(|&i| sections.entries[i].id).collect::<Vec<_>>();
        assert_eq!(ids(&shown[2]), vec![3, 1]);
        assert_eq!(shown[2].title, "demo");
        assert_eq!(shown[1].title, "Recently used");
    }

    #[test]
    fn recent_updates_insert_after_favorites_and_search_filters_names() {
        let texts = |_: &str| None;
        let mut sections = Sections::build(&store(), &Library::default(), &[], &texts);
        assert!(sections.set_recent(&[1]));
        assert!(!sections.set_recent(&[1]));
        assert_eq!(sections.visible("")[1].kind, SectionKind::Recent);
        assert_eq!(sections.visible("habb")[0].entries.len(), 2);
        assert!(sections.visible("zzz").is_empty());
        assert_eq!(seeded_color(37), 15964719);
    }
}
