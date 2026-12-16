use proto::messages::InventoryItem;

const POSTIT: i32 = 5;
const POSTER: i32 = 6;
const ALWAYS_GROUPED: [i32; 3] = [19, 24, 25];

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub type_id: i32,
    pub wall: bool,
    pub category: i32,
    pub items: Vec<InventoryItem>,
}

impl Group {
    pub fn count(&self) -> i32 {
        if self.category == POSTIT {
            self.items.iter().map(|i| i.data.state.parse::<i32>().unwrap_or(1)).sum()
        } else {
            self.items.len() as i32
        }
    }

    pub fn first(&self) -> &InventoryItem {
        &self.items[0]
    }

    fn accepts(&self, item: &InventoryItem) -> bool {
        self.type_id == item.type_id && self.wall == item.wall && (item.category != POSTER || self.first().data.state == item.data.state)
    }
}

fn groupable(item: &InventoryItem) -> bool {
    (item.groupable && !item.rented()) || ALWAYS_GROUPED.contains(&item.category)
}

pub fn group(items: &[InventoryItem]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for item in items {
        let target = if groupable(item) { groups.iter_mut().find(|g| groupable(g.first()) && g.accepts(item)) } else { None };
        match target {
            Some(g) => g.items.push(item.clone()),
            None => groups.push(Group { type_id: item.type_id, wall: item.wall, category: item.category, items: vec![item.clone()] }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::StuffData;

    fn item(id: i32, type_id: i32, groupable: bool) -> InventoryItem {
        InventoryItem {
            id,
            wall: false,
            ref_id: id,
            type_id,
            category: 1,
            data: StuffData::default(),
            recyclable: false,
            tradeable: true,
            groupable,
            sellable: false,
            expires_in: -1,
            rent_started: false,
            flat_id: -1,
            extra: 0,
        }
    }

    #[test]
    fn groupable_items_stack_by_type() {
        let groups = group(&[item(1, 30, true), item(2, 31, true), item(3, 30, true), item(4, 30, false)]);
        assert_eq!(groups.len(), 3);
        assert_eq!((groups[0].type_id, groups[0].count()), (30, 2));
        assert_eq!(groups[2].count(), 1);
    }
}
