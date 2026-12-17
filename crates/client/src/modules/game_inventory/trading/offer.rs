use proto::messages::{StuffData, TradeItem};

pub const POSTER: i32 = 6;
pub const GUILD_FURNI: i32 = 17;
const GUILD_VALUES: std::ops::Range<usize> = 1..5;

#[derive(Debug, Clone, PartialEq)]
pub struct TradeGroup {
    pub key: String,
    pub type_id: i32,
    pub wall: bool,
    pub category: i32,
    pub items: Vec<TradeItem>,
}

impl TradeGroup {
    pub fn peek(&self) -> &TradeItem {
        self.items.last().expect("trade groups are never empty")
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }
}

pub fn guild_furni_type(type_id: i32, data: &StuffData) -> String {
    let mut key = type_id.to_string();
    for i in GUILD_VALUES {
        key.push(',');
        key.push_str(data.values.strings().get(i).map_or("", String::as_str));
    }
    key
}

pub fn item_group_key(wall: bool, type_id: i32, category: i32, data: &StuffData) -> String {
    match category {
        POSTER => format!("{type_id}poster{}", data.state),
        GUILD_FURNI => guild_furni_type(type_id, data),
        _ => format!("{}{type_id}", if wall { "I" } else { "S" }),
    }
}

pub fn populate(items: &[TradeItem], external_image: impl Fn(i32) -> bool) -> Vec<TradeGroup> {
    let mut groups: Vec<TradeGroup> = Vec::new();
    for item in items {
        let external = external_image(item.type_id);
        let mut key = format!("{}{}", if item.wall { "I" } else { "S" }, item.type_id);
        if !item.groupable || external {
            key = format!("itemid{}", item.id);
        }
        match item.category {
            POSTER => key = format!("{}poster{}", item.type_id, item.data.state),
            GUILD_FURNI => key = guild_furni_type(item.type_id, &item.data),
            _ => {}
        }
        match groups.iter_mut().find(|g| g.key == key) {
            Some(group) if item.groupable && !external => group.items.push(item.clone()),
            Some(_) => {}
            None => {
                groups.push(TradeGroup { key, type_id: item.type_id, wall: item.wall, category: item.category, items: vec![item.clone()] })
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::StuffValues;

    fn item(id: i32, type_id: i32, category: i32, groupable: bool) -> TradeItem {
        TradeItem {
            id,
            wall: false,
            ref_id: id + 1000,
            type_id,
            category,
            groupable,
            data: StuffData { state: "0".into(), unique_serial: None, chest_name: String::new(), values: Default::default() },
            created: (1, 1, 2020),
            extra: 0,
        }
    }

    #[test]
    fn groupable_items_stack_and_singles_keep_their_own_key() {
        let groups = populate(&[item(1, 30, 1, true), item(2, 30, 1, true), item(3, 30, 1, false), item(4, 31, 1, true)], |_| false);
        let keys: Vec<&str> = groups.iter().map(|g| g.key.as_str()).collect();
        assert_eq!(keys, ["S30", "itemid3", "S31"]);
        assert_eq!(groups[0].count(), 2);
        assert_eq!(groups[0].peek().id, 2);
    }

    #[test]
    fn a_taken_key_drops_the_ungroupable_item() {
        let groups = populate(&[item(1, 30, POSTER, false), item(2, 30, POSTER, false)], |_| false);
        assert_eq!((groups.len(), groups[0].count()), (1, 1));
    }

    #[test]
    fn external_images_never_stack() {
        let groups = populate(&[item(1, 30, 1, true), item(2, 30, 1, true)], |t| t == 30);
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn guild_furni_keys_carry_the_badge_values() {
        let data = StuffData {
            values: StuffValues::Strings(["0", "12", "b05", "ff0000", "00ff00"].map(String::from).to_vec()),
            ..StuffData::default()
        };
        assert_eq!(guild_furni_type(40, &data), "40,12,b05,ff0000,00ff00");
        assert_eq!(item_group_key(true, 7, 1, &data), "I7");
    }
}
