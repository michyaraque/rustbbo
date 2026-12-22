use std::rc::Rc;

use assets::gamedata::Gamedata;
use proto::messages::ChestItemType;

use crate::modules::game_wired::menu::table::{Cell, TableRow};
use crate::modules::game_wired::variables::locale_compare;

const POSTER: &str = "poster";
const MIN_SEARCH: usize = 2;
const FLOOR: &str = "inventory.filter.placement.floor";
const WALL: &str = "inventory.filter.placement.wall";

fn poster_ids() -> impl Iterator<Item = i32> {
    (1..=59).chain([83]).chain(500..=518).chain(520..=523).chain(1000..=1006).chain(2000..=2008)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub kind: ChestItemType,
    name: String,
    lower_name: String,
    code: String,
    placement: Rc<str>,
}

impl Item {
    fn new(kind: ChestItemType, name: String, code: String, placement: &Rc<str>) -> Self {
        Self { kind, lower_name: name.to_lowercase(), name, code, placement: placement.clone() }
    }

    fn matches(&self, terms: &[&str]) -> bool {
        terms.iter().all(|term| self.lower_name.contains(term) || self.code.contains(term))
    }
}

impl TableRow for Rc<Item> {
    fn id(&self) -> String {
        format!("{}-{}", i32::from(self.kind.is_wall_item), self.code)
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.name.clone()).inspectable(false, None),
            1 => Cell::text(self.code.clone()).inspectable(false, None),
            _ => Cell::text(&*self.placement),
        }
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        column == 0 && self.name != old.name
    }
}

pub fn code_of(gamedata: &Gamedata, item: &ChestItemType) -> Option<String> {
    let kind = if item.is_wall_item { gamedata.furnidata.wall(item.type_id) } else { gamedata.furnidata.floor(item.type_id) }?;
    if item.is_wall_item && &*kind.classname == POSTER {
        return Some(format!("{POSTER}*{}", item.legacy_poster_id));
    }
    Some(kind.classname.to_string())
}

pub fn catalogue(gamedata: &Gamedata) -> Vec<Rc<Item>> {
    let text = |key: &str| -> Rc<str> { gamedata.texts.get(key).unwrap_or_else(|| key.to_string()).into() };
    let (floor, wall) = (text(FLOOR), text(WALL));
    let mut items = Vec::with_capacity(gamedata.furnidata.len());
    for (kind, on_wall) in gamedata.furnidata.types().filter(|(kind, _)| !kind.classname.is_empty()) {
        let placement = if on_wall { &wall } else { &floor };
        let of = |poster: String| ChestItemType { is_wall_item: on_wall, type_id: kind.id, legacy_poster_id: poster };
        if on_wall && &*kind.classname == POSTER {
            items.extend(poster_ids().map(|id| {
                let key = format!("poster_{id}_name");
                let name = gamedata.texts.get(&key).unwrap_or(key);
                Rc::new(Item::new(of(id.to_string()), name, format!("{POSTER}*{id}"), placement))
            }));
            continue;
        }
        let name = if kind.name.is_empty() { &kind.classname } else { &kind.name };
        items.push(Rc::new(Item::new(of(String::new()), name.to_string(), kind.classname.to_string(), placement)));
    }
    items.sort_by(|a, b| locale_compare(&a.name, &b.name).then_with(|| a.code.cmp(&b.code)));
    items
}

pub fn search_text(typed: &str) -> &str {
    if typed.encode_utf16().count() < MIN_SEARCH { "" } else { typed }
}

pub fn search(items: &[Rc<Item>], typed: &str) -> Vec<Rc<Item>> {
    let lower = search_text(typed).to_lowercase();
    let terms: Vec<&str> = lower.split(' ').collect();
    items.iter().filter(|i| i.matches(&terms)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, code: &str) -> Rc<Item> {
        Rc::new(Item::new(ChestItemType::default(), name.into(), code.into(), &"Floor".into()))
    }

    fn found(items: &[Rc<Item>], typed: &str) -> Vec<String> {
        search(items, typed).iter().map(|i| i.code.clone()).collect()
    }

    #[test]
    fn a_search_needs_two_letters_and_every_word() {
        let items = [item("Red Chair", "chair_a*2"), item("Blue Chair", "chair_a*3"), item("Lamp", "red_lamp")];
        assert_eq!(found(&items, "x").len(), 3);
        assert_eq!(found(&items, "chair RED"), ["chair_a*2"]);
        assert_eq!(found(&items, "red"), ["chair_a*2", "red_lamp"]);
        assert_eq!(found(&items, "chair_a*3"), ["chair_a*3"]);
        assert!(found(&items, "chair green").is_empty());
    }

    #[test]
    fn every_reference_poster_is_listed_once() {
        let ids: Vec<i32> = poster_ids().collect();
        assert_eq!(ids.len(), 99);
        assert!(ids.contains(&83) && !ids.contains(&519) && !ids.contains(&60));
    }
}
