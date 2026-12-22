use proto::messages::{Badge, BadgesFragment, MAX_WORN_BADGES};

use super::badge_filter::BadgeFilter;
use crate::session::unseen::{UnseenCategory, UnseenItems};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedBadge {
    pub badge: Badge,
    pub unseen: bool,
}

#[derive(Default)]
pub struct Badges {
    list: Vec<OwnedBadge>,
    worn: Vec<String>,
    fragments: Vec<Option<Vec<Badge>>>,
    pub loaded: bool,
    pub requested: bool,
    pub selected: Option<String>,
    pub filter: BadgeFilter,
}

impl Badges {
    pub fn add_fragment(&mut self, fragment: BadgesFragment, unseen: &UnseenItems) {
        let total = fragment.total.max(1) as usize;
        if self.fragments.len() != total {
            self.fragments = vec![None; total];
        }
        if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
            *slot = Some(fragment.badges);
        }
        if self.fragments.iter().all(Option::is_some) {
            let badges = std::mem::take(&mut self.fragments).into_iter().flatten().flatten();
            let marked = badges.map(|badge| OwnedBadge { unseen: unseen.is_unseen(UnseenCategory::Badge, badge.id), badge });
            let (mut fresh, known): (Vec<OwnedBadge>, Vec<OwnedBadge>) = marked.partition(|owned| owned.unseen);
            fresh.reverse();
            fresh.extend(known);
            self.list = fresh;
            self.worn.retain(|code| self.list.iter().any(|b| &b.badge.code == code));
            self.loaded = true;
            self.requested = false;
            self.force_selection();
        }
    }

    pub fn update(&mut self, badge: Badge, worn: bool, unseen: bool) {
        let code = badge.code.clone();
        match self.list.iter_mut().find(|b| b.badge.code == code) {
            Some(existing) => {
                existing.badge.owner_count = badge.owner_count;
                existing.badge.rarity = badge.rarity;
                if !worn {
                    self.worn.retain(|other| *other != code);
                }
            }
            None if unseen => self.list.insert(0, OwnedBadge { badge, unseen }),
            None => self.list.push(OwnedBadge { badge, unseen }),
        }
        if worn && !self.is_worn(&code) {
            self.worn.push(code);
        }
        self.force_selection();
    }

    pub fn reset_unseen(&mut self) {
        self.list.iter_mut().for_each(|badge| badge.unseen = false);
    }

    pub fn remove(&mut self, code: &str) {
        self.list.retain(|b| b.badge.code != code);
        self.worn.retain(|c| c != code);
        if self.selected.as_deref() == Some(code) {
            self.selected = None;
        }
        self.force_selection();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn is_worn(&self, code: &str) -> bool {
        self.worn.iter().any(|c| c == code)
    }

    pub fn worn(&self) -> impl Iterator<Item = &OwnedBadge> {
        self.worn.iter().filter_map(|code| self.list.iter().find(|b| &b.badge.code == code))
    }

    pub fn offer_rarities(&mut self, uncommon: bool) -> bool {
        let Self { list, filter, .. } = self;
        filter.offer_rarities(list, uncommon)
    }

    pub fn refilter(&mut self, uncommon: bool, words: impl Fn(&str) -> [String; 2]) -> bool {
        let Self { list, worn, filter, .. } = self;
        let inactive = list.iter().enumerate().filter(|(_, owned)| !worn.contains(&owned.badge.code));
        filter.list(inactive, uncommon, words)
    }

    pub fn page(&self) -> impl Iterator<Item = &OwnedBadge> {
        self.filter.page().iter().filter_map(|index| self.list.get(*index))
    }

    pub fn inactive(&self) -> impl Iterator<Item = &OwnedBadge> {
        self.list.iter().filter(|b| !self.is_worn(&b.badge.code))
    }

    pub fn get(&self, code: &str) -> Option<&OwnedBadge> {
        self.list.iter().find(|b| b.badge.code == code)
    }

    pub fn can_toggle(&self, code: &str) -> bool {
        self.is_worn(code) || self.worn.len() < MAX_WORN_BADGES
    }

    pub fn toggle(&mut self, code: &str) -> Option<Vec<String>> {
        if !self.can_toggle(code) || self.get(code).is_none() {
            return None;
        }
        if self.is_worn(code) {
            self.worn.retain(|c| c != code);
        } else {
            self.worn.push(code.to_string());
        }
        Some(self.worn.clone())
    }

    pub fn select(&mut self, code: &str) {
        if self.get(code).is_some() {
            self.selected = Some(code.to_string());
        }
    }

    fn force_selection(&mut self) {
        if self.selected.as_deref().is_some_and(|c| self.get(c).is_some()) {
            return;
        }
        let first = self.inactive().next().or_else(|| self.worn().next()).map(|b| b.badge.code.clone());
        self.selected = first;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn badge(id: i32, code: &str) -> Badge {
        Badge { id, code: code.into(), owner_count: 0, rarity: 0 }
    }

    #[test]
    fn fragments_load_then_wearing_is_capped() {
        let mut model = Badges::default();
        model.add_fragment(BadgesFragment { total: 2, index: 1, badges: vec![badge(2, "B")] }, &UnseenItems::default());
        assert!(!model.loaded);
        model.add_fragment(BadgesFragment { total: 2, index: 0, badges: vec![badge(1, "A")] }, &UnseenItems::default());
        assert!(model.loaded);
        assert_eq!(model.selected.as_deref(), Some("A"));
        for (i, code) in ["C", "D", "E", "F"].into_iter().enumerate() {
            model.update(badge(10 + i as i32, code), false, false);
        }
        model.update(badge(20, "NEW"), false, true);
        assert_eq!(model.inactive().next().map(|b| b.badge.code.as_str()), Some("NEW"));
        for code in ["A", "B", "C", "D", "E"] {
            assert!(model.toggle(code).is_some());
        }
        assert!(!model.can_toggle("F") && model.toggle("F").is_none());
        assert_eq!(model.toggle("B"), Some(vec!["A".into(), "C".into(), "D".into(), "E".into()]));
        let worn: Vec<&str> = model.worn().map(|b| b.badge.code.as_str()).collect();
        assert_eq!(worn, ["A", "C", "D", "E"]);
        model.remove("A");
        assert!(!model.is_worn("A"));
    }

    #[test]
    fn unseen_badges_come_first_and_updates_can_take_a_badge_off() {
        let mut unseen = UnseenItems::default();
        unseen.add(UnseenCategory::Badge.id(), &[2, 3]);
        let mut model = Badges::default();
        let badges = vec![badge(1, "A"), badge(2, "B"), badge(3, "C")];
        model.add_fragment(BadgesFragment { total: 1, index: 0, badges }, &unseen);
        let marks: Vec<(&str, bool)> = model.inactive().map(|owned| (owned.badge.code.as_str(), owned.unseen)).collect();
        assert_eq!(marks, [("C", true), ("B", true), ("A", false)]);
        model.update(badge(1, "A"), true, false);
        assert!(model.is_worn("A"));
        model.update(badge(1, "A"), false, false);
        assert!(!model.is_worn("A"));
    }
}
