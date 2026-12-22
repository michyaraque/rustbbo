use std::borrow::Cow;

use ahash::AHashMap;
use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{InventoryItem, StuffData, StuffValues};

use crate::imaging::furni_image::item_class_name;
use crate::imaging::item_overlay::Mark;

const POSTIT: i32 = 5;
const WALL_PAPER: i32 = 2;
const FLOOR: i32 = 3;
const LANDSCAPE: i32 = 4;
pub const POSTER: i32 = 6;
const TRAX_SONG: i32 = 8;
const GUILD_FURNI: i32 = 17;
const MONSTERPLANT_SEED: i32 = 19;
const FURNI_CHEST: i32 = 24;
const COINS_CHEST: i32 = 25;
const ALWAYS_GROUPED: [i32; 3] = [MONSTERPLANT_SEED, FURNI_CHEST, COINS_CHEST];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Item(Mark),
    FurniChest(i32),
    CoinsChest(i32),
}

impl Overlay {
    pub fn of(category: i32, data: &StuffData) -> Option<Self> {
        if let Some(mark) = Mark::limited(data).or_else(|| Mark::rarity(data)) {
            return Some(Self::Item(mark));
        }
        match category {
            FURNI_CHEST => Some(Self::FurniChest(contents_count(data))),
            COINS_CHEST => Some(Self::CoinsChest(contents_count(data))),
            _ => None,
        }
    }
}

fn contents_count(data: &StuffData) -> i32 {
    data.values.get("contents_count").and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn blank_chest(item: &InventoryItem) -> bool {
    contents_count(&item.data) == 0 && item.data.chest_name.is_empty()
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupKey {
    type_id: i32,
    wall: bool,
    poster_state: Option<String>,
    guild: Option<StuffValues>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub class: Cow<'a, str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub type_id: i32,
    pub wall: bool,
    pub category: i32,
    pub items: Vec<InventoryItem>,
    pub name: String,
    pub description: String,
    pub creation: usize,
    pub unseen: bool,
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

    pub fn key(&self) -> GroupKey {
        let first = self.first();
        GroupKey {
            type_id: self.type_id,
            wall: self.wall,
            poster_state: (first.category == POSTER).then(|| first.data.state.clone()),
            guild: (first.category == GUILD_FURNI).then(|| first.data.values.clone()),
        }
    }

    pub fn next_to_place(&self, current: usize, locked: impl Fn(&InventoryItem) -> bool) -> Option<usize> {
        if self.category == POSTIT {
            return (self.count() > 1).then_some(0);
        }
        (0..current.min(self.items.len())).rev().find(|&i| !locked(&self.items[i]))
    }

    pub fn peek(&self) -> &InventoryItem {
        self.items.last().expect("groups are never empty")
    }

    pub fn names_itself(&self) -> bool {
        matches!(self.category, TRAX_SONG | POSTER)
    }

    pub fn is_song(&self) -> bool {
        self.category == TRAX_SONG
    }

    fn accepts(&self, item: &InventoryItem) -> bool {
        if self.type_id != item.type_id || self.wall != item.wall {
            return false;
        }
        match item.category {
            POSTER => self.first().data.state == item.data.state,
            GUILD_FURNI => guild_compare(&item.data.values, &self.first().data.values),
            MONSTERPLANT_SEED => self.first().data.values.get("rarity") == item.data.values.get("rarity"),
            FURNI_CHEST | COINS_CHEST => blank_chest(self.first()) && blank_chest(item),
            _ => true,
        }
    }

    pub fn describe<'a>(&'a self, furnidata: &'a Furnidata) -> Option<Description<'a>> {
        let kind = if self.wall { furnidata.wall(self.type_id) } else { furnidata.floor(self.type_id) }?;
        let (name, text) = if self.names_itself() { (&*self.name, &*self.description) } else { (&*kind.name, &*kind.description) };
        let class = item_class_name(furnidata, self.wall, self.type_id, &self.peek().data.state)?;
        Some(Description { name, text, class })
    }

    pub fn overlay(&self) -> Option<Overlay> {
        Overlay::of(self.category, &self.first().data)
    }
}

fn guild_compare(left: &StuffValues, right: &StuffValues) -> bool {
    let (StuffValues::Strings(left), StuffValues::Strings(right)) = (left, right) else {
        return false;
    };
    left.iter().enumerate().skip(1).all(|(index, value)| right.get(index) == Some(value))
}

pub fn label(group: &Group, kind: Option<&FurniType>, texts: impl Fn(&str) -> Option<String>) -> (String, String) {
    let fixed = match group.category {
        WALL_PAPER => Some("wallpaper"),
        FLOOR => Some("floor"),
        LANDSCAPE => Some("landscape"),
        _ => None,
    };
    if let Some(key) = fixed {
        let text = |part: &str| texts(&format!("inventory.furni.item.{key}.{part}")).unwrap_or_default();
        return (text("name"), text("desc"));
    }
    match group.category {
        POSTER => {
            let state = &group.peek().data.state;
            let text = |part: &str| texts(&format!("poster_{state}_{part}")).unwrap_or_default();
            (text("name"), text("desc"))
        }
        TRAX_SONG => (String::new(), String::new()),
        _ => kind.map_or_else(Default::default, |k| (k.name.to_string(), k.description.to_string())),
    }
}

fn groupable(item: &InventoryItem) -> bool {
    (item.groupable && !item.rented()) || ALWAYS_GROUPED.contains(&item.category)
}

pub fn group(items: &[InventoryItem]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut stacks: AHashMap<(i32, bool), Vec<usize>> = AHashMap::new();
    for item in items {
        let stackable = groupable(item);
        let same_type = stackable.then(|| stacks.entry((item.type_id, item.wall)).or_default());
        if let Some(&target) = same_type.as_ref().and_then(|same| same.iter().find(|&&i| groups[i].accepts(item))) {
            groups[target].items.push(item.clone());
            continue;
        }
        if let Some(same) = same_type {
            same.push(groups.len());
        }
        groups.push(Group {
            type_id: item.type_id,
            wall: item.wall,
            category: item.category,
            items: vec![item.clone()],
            name: String::new(),
            description: String::new(),
            creation: groups.len(),
            unseen: false,
        });
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn only_empty_unnamed_chests_stack() {
        let chest = |id: i32, count: &str, name: &str| {
            let mut item = item(id, 30, true);
            item.category = FURNI_CHEST;
            item.data.chest_name = name.into();
            item.data.values = proto::messages::StuffValues::Map(vec![("contents_count".into(), count.into())]);
            item
        };
        let groups = group(&[chest(1, "0", ""), chest(2, "0", ""), chest(3, "4", ""), chest(4, "0", "Prizes")]);
        assert_eq!(groups.iter().map(|g| g.items.len()).collect::<Vec<_>>(), [2, 1, 1]);
        assert_eq!(groups[1].overlay(), Some(Overlay::FurniChest(4)));
    }

    #[test]
    fn groupable_items_stack_by_type() {
        let groups = group(&[item(1, 30, true), item(2, 31, true), item(3, 30, true), item(4, 30, false)]);
        assert_eq!(groups.len(), 3);
        assert_eq!((groups[0].type_id, groups[0].count()), (30, 2));
        assert_eq!(groups[2].count(), 1);
    }

    #[test]
    fn guild_furni_group_by_their_stuff_data() {
        let guild = |id: i32, state: &str, color: &str| {
            let mut item = item(id, 30, true);
            item.category = GUILD_FURNI;
            item.data.state = state.into();
            item.data.values = StuffValues::Strings(vec![
                state.into(),
                "7".into(),
                "b01014s01024".into(),
                color.into(),
                "E8E8E8".into(),
            ]);
            item
        };
        let groups = group(&[guild(1, "0", "FFD601"), guild(2, "1", "FFD601"), guild(3, "0", "1F8BD8")]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].count(), 2);
    }

    #[test]
    fn the_next_item_to_place_walks_down_past_locked_items() {
        let items: Vec<InventoryItem> = (0..4).map(|i| item(i, 7, true)).collect();
        let stack = &group(&items)[0];
        assert_eq!(stack.next_to_place(3, |_| false), Some(2));
        assert_eq!(stack.next_to_place(3, |i| i.id == 2), Some(1));
        assert_eq!(stack.next_to_place(0, |_| false), None);
        assert_eq!(stack.next_to_place(9, |_| false), Some(3));
    }

    #[test]
    fn post_its_always_continue_from_the_first_stack_while_some_are_left() {
        let mut note = item(1, 9, true);
        note.category = POSTIT;
        note.data.state = "3".into();
        assert_eq!(group(&[note.clone()])[0].next_to_place(0, |_| false), Some(0));
        note.data.state = "1".into();
        assert_eq!(group(&[note])[0].next_to_place(0, |_| false), None);
    }

    #[test]
    fn groups_keep_their_key_when_items_change() {
        let items: Vec<InventoryItem> = (0..3).map(|i| item(i, 7, true)).collect();
        let before = group(&items)[0].key();
        assert_eq!(group(&items[1..])[0].key(), before);
        assert_ne!(group(&[item(9, 8, true)])[0].key(), before);
    }
}
