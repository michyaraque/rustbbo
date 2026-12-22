use std::cmp::Reverse;

use ahash::{AHashMap, AHashSet};
use proto::messages::InventoryItem;

use super::Inventory;
use super::model::Group;
use super::view::{Category, InventoryView};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::Ctx;
use crate::session::unseen::{UnseenCategory, UnseenItems};
use crate::widgets::counter;

const TABS: [(&str, UnseenCategory); 5] = [
    ("furni", UnseenCategory::OwnedFurni),
    ("collectibles", UnseenCategory::Collectibles),
    ("pets", UnseenCategory::Pet),
    ("badges", UnseenCategory::Badge),
    ("bots", UnseenCategory::Bot),
];
const COUNTER: &str = "unseen_counter";
const COUNTER_MARGIN: i32 = 3;

pub fn category(shown: Category) -> Option<UnseenCategory> {
    match shown {
        Category::Furni => Some(UnseenCategory::OwnedFurni),
        Category::Rooms => None,
        Category::Collectibles => Some(UnseenCategory::Collectibles),
        Category::Pets => Some(UnseenCategory::Pet),
        Category::Bots => Some(UnseenCategory::Bot),
        Category::Badges => Some(UnseenCategory::Badge),
    }
}

#[derive(Debug, Default)]
pub struct UnseenFurni {
    updated: AHashSet<i32>,
    raised: AHashMap<i32, u32>,
    last_raise: u32,
    seen_revision: Option<u32>,
}

impl UnseenFurni {
    pub fn updated(&mut self, items: &[InventoryItem]) {
        self.updated.extend(items.iter().map(|item| item.id));
    }

    pub fn reset(&mut self, items: &[InventoryItem]) {
        if !self.updated.is_empty() {
            let rented: AHashSet<i32> = items.iter().filter(|item| item.rented()).map(|item| item.id).collect();
            self.updated.retain(|id| rented.contains(id));
        }
    }

    pub fn mark(&mut self, groups: &mut [Group], unseen: &UnseenItems) {
        let ids: AHashSet<i32> =
            [UnseenCategory::OwnedFurni, UnseenCategory::RentedFurni].into_iter().flat_map(|kind| unseen.ids(kind)).copied().collect();
        if ids.is_empty() && self.updated.is_empty() && self.raised.is_empty() {
            return;
        }
        for group in groups.iter_mut() {
            let first = group.items.iter().map(|item| item.id).find(|id| ids.contains(id));
            group.unseen = first.is_some() || group.items.iter().any(|item| self.updated.contains(&item.id));
            if let Some(id) = first.filter(|id| !self.raised.contains_key(id)) {
                self.last_raise += 1;
                self.raised.insert(id, self.last_raise);
            }
        }
        if !self.raised.is_empty() {
            groups.sort_by_cached_key(|group| Reverse(group.items.iter().filter_map(|item| self.raised.get(&item.id)).max().copied()));
        }
    }
}

impl InventoryView {
    pub fn count_unseen(&mut self, unseen: &UnseenItems, ui: &UiContent, text: &mut TextCache) {
        let Some(tabs) = self.window.root.find_mut("tabs") else { return };
        for (name, category) in TABS {
            let Some(tab) = tabs.find_mut(name) else { continue };
            let count = unseen.count(category) as i32;
            counter::pin(tab, count, ui, text, (COUNTER_MARGIN, COUNTER_MARGIN));
        }
    }

    pub fn place_counters(&mut self) {
        self.window.amend(&["tabs"], |tabs| {
            for (name, _) in TABS {
                let Some(tab) = tabs.find_mut(name) else { continue };
                let width = tab.rect.w;
                if let Some(counter) = tab.children.iter_mut().find(|child| &*child.name == COUNTER) {
                    counter.rect.x = width - counter.rect.w - COUNTER_MARGIN;
                }
            }
        });
    }
}

impl Inventory {
    pub(super) fn sync_unseen(&mut self, ctx: &mut Ctx) {
        let revision = ctx.state.unseen.revision();
        let Some(boot) = ctx.state.boot.clone() else { return };
        if self.unseen.seen_revision.replace(revision) == Some(revision) {
            return;
        }
        if self.loaded {
            self.refresh(ctx);
        }
        self.refresh_pets(ctx);
        self.refresh_bots(ctx);
        self.refresh_badges(ctx);
        if let Some(view) = self.view.as_mut() {
            view.count_unseen(&ctx.state.unseen, &boot.content.ui, &mut ctx.state.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_inventory::model::group;

    fn items(types: &[i32]) -> Vec<InventoryItem> {
        types
            .iter()
            .zip(1..)
            .map(|(type_id, id)| InventoryItem { id, type_id: *type_id, groupable: true, expires_in: -1, ..InventoryItem::default() })
            .collect()
    }

    fn order(groups: &[Group]) -> Vec<(i32, bool)> {
        groups.iter().map(|group| (group.type_id, group.unseen)).collect()
    }

    #[test]
    fn unseen_furni_rise_once_and_keep_their_place_after_the_reset() {
        let items = items(&[7, 8, 9, 7]);
        let (mut furni, mut unseen) = (UnseenFurni::default(), UnseenItems::default());
        let mut groups = group(&items);
        furni.mark(&mut groups, &unseen);
        assert_eq!(order(&groups), [(7, false), (8, false), (9, false)]);
        unseen.add(UnseenCategory::OwnedFurni.id(), &[2, 3]);
        furni.mark(&mut groups, &unseen);
        assert_eq!(order(&groups), [(9, true), (8, true), (7, false)]);
        unseen.reset_category(UnseenCategory::OwnedFurni);
        let mut groups = group(&items);
        furni.mark(&mut groups, &unseen);
        assert_eq!(order(&groups), [(9, false), (8, false), (7, false)]);
    }

    #[test]
    fn furni_that_arrive_stand_out_until_the_reset() {
        let items = items(&[7, 8]);
        let (mut furni, unseen) = (UnseenFurni::default(), UnseenItems::default());
        furni.updated(&items[1..]);
        let mut groups = group(&items);
        furni.mark(&mut groups, &unseen);
        assert_eq!(order(&groups), [(7, false), (8, true)]);
        furni.reset(&items);
        let mut groups = group(&items);
        furni.mark(&mut groups, &unseen);
        assert_eq!(order(&groups), [(7, false), (8, false)]);
    }
}
