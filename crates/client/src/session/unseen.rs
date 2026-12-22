use proto::wire::Reader;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnseenCategory {
    OwnedFurni = 1,
    RentedFurni = 2,
    Pet = 3,
    Badge = 4,
    Bot = 5,
    Games = 6,
    Collectibles = 7,
}

impl UnseenCategory {
    pub const INVENTORY: [UnseenCategory; 5] = [Self::OwnedFurni, Self::RentedFurni, Self::Pet, Self::Badge, Self::Bot];

    pub fn id(self) -> i32 {
        self as i32
    }
}

#[derive(Debug, Clone, Default)]
pub struct UnseenItems {
    items: Vec<(i32, Vec<i32>)>,
    revision: u32,
}

impl UnseenItems {
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn parse(&mut self, r: &mut Reader) {
        let categories = r.int().unwrap_or(0).max(0);
        for _ in 0..categories {
            let (Ok(category), Ok(count)) = (r.int(), r.int()) else { break };
            let ids: Vec<i32> = (0..count.max(0)).map_while(|_| r.int().ok()).collect();
            self.add(category, &ids);
        }
    }

    pub fn add(&mut self, category: i32, ids: &[i32]) {
        let index = match self.items.iter().position(|(c, _)| *c == category) {
            Some(index) => index,
            None => {
                self.items.push((category, Vec::new()));
                self.items.len() - 1
            }
        };
        let set = &mut self.items[index].1;
        for id in ids {
            if !set.contains(id) {
                set.push(*id);
            }
        }
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn ids(&self, category: UnseenCategory) -> &[i32] {
        self.items.iter().find(|(c, _)| *c == category.id()).map_or(&[], |(_, ids)| ids)
    }

    pub fn count(&self, category: UnseenCategory) -> usize {
        self.items.iter().find(|(c, _)| *c == category.id()).map_or(0, |(_, ids)| ids.len())
    }

    pub fn inventory_count(&self) -> usize {
        UnseenCategory::INVENTORY.iter().map(|c| self.count(*c)).sum()
    }

    pub fn is_unseen(&self, category: UnseenCategory, id: i32) -> bool {
        self.items.iter().any(|(c, ids)| *c == category.id() && ids.contains(&id))
    }

    pub fn remove(&mut self, category: UnseenCategory, id: i32) -> bool {
        let Some((_, ids)) = self.items.iter_mut().find(|(c, _)| *c == category.id()) else { return false };
        let Some(index) = ids.iter().position(|unseen| *unseen == id) else { return false };
        ids.remove(index);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn reset_category(&mut self, category: UnseenCategory) -> bool {
        if self.count(category) == 0 {
            return false;
        }
        self.items.retain(|(c, _)| *c != category.id());
        self.revision = self.revision.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_sum_the_inventory_categories_only() {
        let mut unseen = UnseenItems::default();
        unseen.add(UnseenCategory::OwnedFurni.id(), &[1, 2, 2]);
        unseen.add(UnseenCategory::Badge.id(), &[7]);
        unseen.add(UnseenCategory::Games.id(), &[3]);
        assert_eq!(unseen.inventory_count(), 3);
        assert_eq!(unseen.count(UnseenCategory::Games), 1);
        assert!(unseen.is_unseen(UnseenCategory::OwnedFurni, 2));
        assert!(unseen.remove(UnseenCategory::Badge, 7) && !unseen.remove(UnseenCategory::Badge, 7));
        unseen.add(UnseenCategory::Badge.id(), &[7]);
        let before = unseen.revision();
        assert!(unseen.reset_category(UnseenCategory::OwnedFurni));
        assert!(!unseen.reset_category(UnseenCategory::Pet));
        assert_eq!(unseen.inventory_count(), 1);
        assert_ne!(unseen.revision(), before);
    }
}
