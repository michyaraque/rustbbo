use std::collections::BTreeSet;

use super::badges::OwnedBadge;
use super::pages::Pages;
use crate::session::badges::is_standalone_tier;

const ACHIEVEMENT_PREFIX: &str = "ACH_";
const CHOOSABLE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeKind {
    #[default]
    All,
    Normal,
    Achievements,
}

impl BadgeKind {
    pub const ALL: [Self; 3] = [Self::All, Self::Normal, Self::Achievements];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "inventory.badges.filter.all",
            Self::Normal => "inventory.badges.filter.normal_badges",
            Self::Achievements => "inventory.badges.filter.achievements",
        }
    }

    fn accepts(self, code: &str) -> bool {
        match self {
            Self::All => true,
            Self::Normal => !code.starts_with(ACHIEVEMENT_PREFIX),
            Self::Achievements => code.starts_with(ACHIEVEMENT_PREFIX),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RarityFilter {
    #[default]
    All,
    Common,
    Tier(i32),
}

impl RarityFilter {
    fn accepts(self, rarity: i32, uncommon: bool) -> bool {
        match self {
            Self::All => true,
            Self::Common => !is_standalone_tier(rarity, uncommon),
            Self::Tier(tier) => rarity == tier,
        }
    }
}

fn rarities(list: &[OwnedBadge], uncommon: bool) -> Vec<RarityFilter> {
    let tiers: BTreeSet<i32> = list.iter().map(|owned| owned.badge.rarity).collect();
    let common = tiers.iter().any(|tier| !is_standalone_tier(*tier, uncommon)).then_some(RarityFilter::Common);
    let rare = tiers.into_iter().filter(|tier| is_standalone_tier(*tier, uncommon)).map(RarityFilter::Tier);
    std::iter::once(RarityFilter::All).chain(common).chain(rare).collect()
}

#[derive(Debug, Default)]
pub struct BadgeFilter {
    pub kind: BadgeKind,
    pub rarity: RarityFilter,
    pub text: String,
    pub pages: Pages,
    rarities: Vec<RarityFilter>,
    shown: Vec<usize>,
    listed: (BadgeKind, RarityFilter, String),
}

impl BadgeFilter {
    pub fn offer_rarities(&mut self, list: &[OwnedBadge], uncommon: bool) -> bool {
        let offered = rarities(list, uncommon);
        let changed = offered != self.rarities;
        self.rarities = offered;
        if !self.is_choosable() || !self.rarities.contains(&self.rarity) {
            self.rarity = RarityFilter::All;
        }
        changed
    }

    pub fn rarities(&self) -> &[RarityFilter] {
        &self.rarities
    }

    pub fn is_choosable(&self) -> bool {
        self.rarities.len() > CHOOSABLE
    }

    pub fn chosen(&self) -> usize {
        self.rarities.iter().position(|rarity| *rarity == self.rarity).unwrap_or(0)
    }

    pub fn list<'a>(
        &mut self,
        badges: impl Iterator<Item = (usize, &'a OwnedBadge)>,
        uncommon: bool,
        words: impl Fn(&str) -> [String; 2],
    ) -> bool {
        let searched_anew = (self.listed.0, self.listed.1, &self.listed.2) != (self.kind, self.rarity, &self.text);
        if searched_anew {
            self.listed = (self.kind, self.rarity, self.text.clone());
            self.pages.rewind();
        }
        let text = self.text.to_lowercase();
        self.shown.clear();
        self.shown.extend(
            badges
                .filter(|(_, owned)| {
                    let Self { kind, rarity, .. } = self;
                    let code = owned.badge.code.as_str();
                    kind.accepts(code)
                        && rarity.accepts(owned.badge.rarity, uncommon)
                        && (text.is_empty() || words(code).iter().any(|word| word.to_lowercase().contains(&text)))
                })
                .map(|(index, _)| index),
        );
        self.pages.set_total(self.shown.len());
        searched_anew
    }

    pub fn page(&self) -> &[usize] {
        self.shown.get(self.pages.range()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Badge;

    use super::super::pages::PageClick;
    use super::*;

    fn owned(code: &str, rarity: i32) -> OwnedBadge {
        OwnedBadge { badge: Badge { id: 0, code: code.into(), owner_count: 0, rarity }, unseen: false }
    }

    fn found(filter: &mut BadgeFilter, badges: &[OwnedBadge]) -> Vec<usize> {
        filter.list(badges.iter().enumerate(), false, |code| [format!("Name {code}"), "Lovely".into()]);
        filter.page().to_vec()
    }

    #[test]
    fn badges_pass_by_kind_rarity_and_words() {
        let badges = [owned("ACH_Login1", 0), owned("FAN", 3), owned("ADM", 6), owned("OLD", 1)];
        let mut filter = BadgeFilter::default();
        assert!(filter.offer_rarities(&badges, false) && !filter.offer_rarities(&badges, false));
        assert_eq!(filter.rarities(), [RarityFilter::All, RarityFilter::Common, RarityFilter::Tier(3), RarityFilter::Tier(6)]);
        assert_eq!(found(&mut filter, &badges), [0, 1, 2, 3]);
        filter.kind = BadgeKind::Achievements;
        assert_eq!(found(&mut filter, &badges), [0]);
        filter.kind = BadgeKind::Normal;
        filter.rarity = RarityFilter::Common;
        assert_eq!(found(&mut filter, &badges), [3]);
        filter.rarity = RarityFilter::All;
        filter.text = "fan".into();
        assert_eq!(found(&mut filter, &badges), [1]);
        filter.text = "LOVE".into();
        assert_eq!(found(&mut filter, &badges), [1, 2, 3]);
    }

    #[test]
    fn a_new_search_starts_at_the_first_page() {
        let badges: Vec<_> = (0..500).map(|i| owned(&format!("B{i}"), 0)).collect();
        let mut filter = BadgeFilter::default();
        found(&mut filter, &badges);
        filter.pages.turn(PageClick::At(2));
        assert_eq!(found(&mut filter, &badges)[0], 400, "the same search stays on its page");
        filter.text = "b".into();
        assert_eq!(found(&mut filter, &badges)[0], 0);
    }

    #[test]
    fn a_rarity_that_nobody_can_choose_is_dropped() {
        let mut filter = BadgeFilter { rarity: RarityFilter::Tier(3), ..BadgeFilter::default() };
        filter.offer_rarities(&[owned("FAN", 3)], false);
        assert!(!filter.is_choosable());
        assert_eq!(filter.rarity, RarityFilter::All);
        filter.offer_rarities(&[owned("FAN", 3), owned("A", 1)], true);
        assert_eq!(filter.rarities(), [RarityFilter::All, RarityFilter::Tier(1), RarityFilter::Tier(3)]);
    }
}
