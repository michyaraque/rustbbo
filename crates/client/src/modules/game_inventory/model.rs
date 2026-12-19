use assets::gamedata::FurniType;
use proto::messages::{InventoryItem, StuffValues};

const POSTIT: i32 = 5;
const WALL_PAPER: i32 = 2;
const FLOOR: i32 = 3;
const LANDSCAPE: i32 = 4;
const POSTER: i32 = 6;
const TRAX_SONG: i32 = 8;
const GUILD_FURNI: i32 = 17;
const ALWAYS_GROUPED: [i32; 3] = [19, 24, 25];

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub type_id: i32,
    pub wall: bool,
    pub category: i32,
    pub items: Vec<InventoryItem>,
    pub name: String,
    pub description: String,
    pub creation: usize,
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

    pub fn peek(&self) -> &InventoryItem {
        self.items.last().expect("groups are never empty")
    }

    fn accepts(&self, item: &InventoryItem) -> bool {
        if self.type_id != item.type_id || self.wall != item.wall {
            return false;
        }
        match item.category {
            POSTER => self.first().data.state == item.data.state,
            GUILD_FURNI => guild_compare(&item.data.values, &self.first().data.values),
            _ => true,
        }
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
    for item in items {
        let target = if groupable(item) { groups.iter_mut().find(|g| groupable(g.first()) && g.accepts(item)) } else { None };
        match target {
            Some(g) => g.items.push(item.clone()),
            None => groups.push(Group {
                type_id: item.type_id,
                wall: item.wall,
                category: item.category,
                items: vec![item.clone()],
                name: String::new(),
                description: String::new(),
                creation: groups.len(),
            }),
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
}
