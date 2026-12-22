use std::collections::VecDeque;

use proto::messages::{InventoryItem, StuffData};

const MOST: usize = 500;

#[derive(Debug, Default)]
pub struct PresentCards(VecDeque<(i32, StuffData)>);

impl PresentCards {
    pub fn remember(&mut self, furni_id: i32, data: &StuffData) {
        self.0.retain(|(id, _)| *id != furni_id);
        if self.0.len() == MOST {
            self.0.pop_front();
        }
        self.0.push_back((furni_id, data.clone()));
    }

    pub fn of(&self, item: &InventoryItem) -> Option<&StuffData> {
        let is_it = |id: i32| id == item.ref_id || id.unsigned_abs() == item.id.unsigned_abs();
        self.0.iter().rev().find(|(id, _)| is_it(*id)).map(|(_, data)| data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(message: &str) -> StuffData {
        StuffData { state: message.into(), ..StuffData::default() }
    }

    #[test]
    fn a_picked_up_present_is_found_again_in_the_inventory() {
        let mut cards = PresentCards::default();
        cards.remember(40, &data("first"));
        cards.remember(41, &data("other"));
        cards.remember(40, &data("last"));
        let item = |id: i32, ref_id: i32| InventoryItem { id, ref_id, ..InventoryItem::default() };
        assert_eq!(cards.of(&item(-40, 40)), Some(&data("last")));
        assert_eq!(cards.of(&item(-41, 0)), Some(&data("other")));
        assert_eq!(cards.of(&item(-42, 42)), None);
    }

    #[test]
    fn only_the_latest_presents_are_kept() {
        let mut cards = PresentCards::default();
        (0..=MOST as i32).for_each(|id| cards.remember(id + 1, &data("x")));
        assert_eq!(cards.0.len(), MOST);
        assert_eq!(cards.of(&InventoryItem { id: 1, ref_id: 1, ..InventoryItem::default() }), None);
    }
}
