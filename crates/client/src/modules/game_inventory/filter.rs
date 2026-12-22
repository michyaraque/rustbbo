use std::cmp::Ordering;

use assets::gamedata::{FurniType, base_class};

use super::model::Group;
use crate::search::fuzzy::{Match, Query};

pub const ANY: &str = "any";

const WALL_PAPER: i32 = 2;
const FLOOR: i32 = 3;
const LANDSCAPE: i32 = 4;
const POST_IT: i32 = 5;
const CREDIT_FURNI: i32 = 12;
const FIGURE_PURCHASABLE_SET: i32 = 23;
const TILE_MAX_HEIGHT: f64 = 0.2;

const OTHER_OPTIONS: [(&str, &str); 12] = [
    ("sellable", "Sellable"),
    ("not_sellable", "Not sellable"),
    ("recyclable", "Recyclable"),
    ("not_recyclable", "Not recyclable"),
    ("tradable", "Tradable"),
    ("not_tradable", "Not tradable"),
    ("collectibles", "Collectibles"),
    ("not_collectibles", "Not collectibles"),
    ("ltd", "Limited editions"),
    ("not_ltd", "Not limited editions"),
    ("clothes", "Clothing"),
    ("not_clothes", "Not clothing"),
];
const FLOOR_TYPES: [&str; 12] = [
    "sittable",
    "layable",
    "tiles_or_rugs",
    "ltd",
    "wired",
    "credit_furni",
    "clothes",
    "pet_food",
    "collectibles",
    "tradable",
    "non_tradable",
    "recyclable",
];
const WALL_TYPES: [&str; 8] = ["windows", "dimmers", "stickies", "paintings", "collectibles", "tradable", "non_tradable", "recyclable"];
const LAYOUT_TYPES: [&str; 3] = ["floors", "wallpapers", "landscape"];

pub const SORTS: [(&str, &str); 7] = [
    ("classic", "Default order"),
    ("newest", "Newest"),
    ("oldest", "Oldest"),
    ("most_owned", "Most owned"),
    ("least_owned", "Least owned"),
    ("name_az", "Name A\u{2013}Z"),
    ("name_za", "Name Z\u{2013}A"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MainFilter {
    #[default]
    All,
    FloorItems,
    WallItems,
    RoomLayout,
    FurniType,
    ClothingType,
    Design,
    Environment,
    Others,
}

impl MainFilter {
    pub const ALL: [Self; 9] = [
        Self::All,
        Self::FloorItems,
        Self::WallItems,
        Self::RoomLayout,
        Self::FurniType,
        Self::ClothingType,
        Self::Design,
        Self::Environment,
        Self::Others,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::FloorItems => "floor_items",
            Self::WallItems => "wall_items",
            Self::RoomLayout => "room_layout",
            Self::FurniType => "furni_type",
            Self::ClothingType => "clothing_type",
            Self::Design => "design",
            Self::Environment => "environment",
            Self::Others => "others",
        }
    }

    pub fn is_attribute(self) -> bool {
        matches!(self, Self::FurniType | Self::ClothingType | Self::Design | Self::Environment)
    }

    pub fn label(self, texts: impl Fn(&str) -> Option<String>) -> String {
        let named = match self {
            Self::FurniType => Some(("furnitype", "Furniture type")),
            Self::ClothingType => Some(("clothingtype", "Clothing type")),
            Self::Design => Some(("design", "Design")),
            Self::Environment => Some(("environment", "Environment")),
            Self::Others => Some(("others", "Other")),
            _ => None,
        };
        match named {
            Some((key, default)) => texts(&format!("inventory.filter.{key}")).unwrap_or_else(|| default.to_string()),
            None => texts(&format!("inventory.furni.filter.main.{}", self.id())).unwrap_or_default(),
        }
    }
}

pub struct Item<'a> {
    pub group: &'a Group,
    pub kind: Option<&'a FurniType>,
}

impl Item<'_> {
    fn class(&self) -> &str {
        self.kind.map_or("", |k| base_class(&k.classname))
    }

    fn has_category(&self, categories: &[i32]) -> bool {
        categories.contains(&self.group.category)
    }

    pub fn is_nft(&self) -> bool {
        self.class().starts_with("nft_")
    }

    fn is_clothes(&self) -> bool {
        self.has_category(&[FIGURE_PURCHASABLE_SET])
    }

    fn is_room_layout(&self) -> bool {
        self.has_category(&[WALL_PAPER, FLOOR, LANDSCAPE])
    }

    fn is_ltd(&self) -> bool {
        self.group.peek().data.unique_serial.is_some_and(|(serial, _)| serial > 0)
    }

    fn is_tiles_or_rugs(&self) -> bool {
        let Some(k) = self.kind else { return false };
        let class = base_class(&k.classname);
        if class.starts_with("tile_walkmagic") || class == "hole" || !k.canputstuffon {
            return false;
        }
        if &*k.category == "rug" || &*k.category == "floor" || class.starts_with("carpet") {
            return true;
        }
        !(k.height > TILE_MAX_HEIGHT || !k.canstandon || k.xdim <= 1 || k.ydim <= 1)
    }

    fn data(&self, test: impl Fn(&FurniType) -> bool) -> bool {
        self.kind.is_some_and(test)
    }

    pub fn attribute(&self, main: MainFilter) -> &str {
        let Some(k) = self.kind.filter(|_| !self.group.wall) else { return "" };
        match main {
            MainFilter::FurniType if !self.is_clothes() => &k.category,
            MainFilter::ClothingType if self.is_clothes() => &k.category,
            MainFilter::Design => &k.furniline,
            MainFilter::Environment => &k.environment,
            _ => "",
        }
    }

    fn matches_other(&self, filter: &str) -> bool {
        let base = filter.strip_prefix("not_").unwrap_or(filter);
        let wanted = base == filter;
        let item = self.group.peek();
        match base {
            "sellable" => item.sellable == wanted,
            "tradable" => item.tradeable == wanted,
            "recyclable" => item.recyclable == wanted,
            "collectibles" => self.is_nft() == wanted,
            "ltd" => self.is_ltd() == wanted,
            "clothes" => self.is_clothes() == wanted,
            _ => true,
        }
    }

    fn matches_type(&self, filter: &str) -> bool {
        match filter {
            "sittable" => self.data(|k| k.cansiton),
            "layable" => self.data(|k| k.canlayon),
            "tiles_or_rugs" => self.is_tiles_or_rugs(),
            "ltd" => self.is_ltd(),
            "wired" => self.data(|k| base_class(&k.classname).starts_with("wf_") || k.category.starts_with("wired_")),
            "credit_furni" => self.has_category(&[CREDIT_FURNI]) || self.class().starts_with("CF_"),
            "clothes" => self.is_clothes(),
            "pet_food" => self.data(|k| base_class(&k.classname).starts_with("petfood") || &*k.furniline == "pet_food"),
            "collectibles" => self.is_nft(),
            "tradable" => self.data(|k| k.tradeable),
            "non_tradable" => self.data(|k| !k.tradeable),
            "recyclable" => self.group.peek().recyclable,
            "windows" => {
                self.data(|k| base_class(&k.classname).starts_with("window_") || &*k.furniline == "windows" || &*k.category == "window")
            }
            "dimmers" => {
                self.data(|k| base_class(&k.classname).starts_with("dimmer_") || &*k.category == "dimmer" || &*k.furniline == "dimmers")
            }
            "stickies" => self.has_category(&[POST_IT]),
            "paintings" => self.class().starts_with("diamond_painting"),
            "floors" => self.has_category(&[FLOOR]),
            "wallpapers" => self.has_category(&[WALL_PAPER]),
            "landscape" => self.has_category(&[LANDSCAPE]),
            _ => true,
        }
    }
}

pub fn type_ids<'a>(main: MainFilter, items: impl Iterator<Item = Item<'a>>) -> Vec<String> {
    let mut ids = vec![ANY.to_string()];
    if main.is_attribute() {
        let mut values: Vec<String> = Vec::new();
        for item in items {
            let value = item.attribute(main).trim().to_lowercase();
            if !value.is_empty() && !values.contains(&value) {
                values.push(value);
            }
        }
        values.sort_by(|a, b| locale_cmp(a, b));
        ids.extend(values);
        return ids;
    }
    let fixed: &[&str] = match main {
        MainFilter::Others => &OTHER_OPTIONS.map(|(id, _)| id),
        MainFilter::All | MainFilter::FloorItems => &FLOOR_TYPES,
        MainFilter::WallItems => &WALL_TYPES,
        MainFilter::RoomLayout => &LAYOUT_TYPES,
        _ => &[],
    };
    ids.extend(fixed.iter().map(|s| s.to_string()));
    ids
}

pub fn type_label(main: MainFilter, id: &str, texts: impl Fn(&str) -> Option<String>) -> String {
    if id != ANY {
        if main == MainFilter::Others {
            let default = OTHER_OPTIONS.iter().find(|(o, _)| *o == id).map_or(id, |(_, d)| d);
            return texts(&format!("inventory.filter.others.{id}")).unwrap_or_else(|| default.to_string());
        }
        if main.is_attribute() {
            let spaced = id.replace('_', " ");
            let mut chars = spaced.chars();
            let default = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
            let prefix = match main {
                MainFilter::Design => "product.design",
                MainFilter::Environment => "product.environment",
                _ => "product.type.plural",
            };
            return texts(&format!("{prefix}.{id}")).unwrap_or(default);
        }
    }
    texts(&format!("inventory.furni.filter.type.{id}")).unwrap_or_default()
}

pub fn locale_cmp(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurniFilter {
    pub main: MainFilter,
    pub kind: String,
    pub text: String,
    pub sort: usize,
    pub showing_nfts: bool,
}

impl Default for FurniFilter {
    fn default() -> Self {
        Self { main: MainFilter::All, kind: ANY.into(), text: String::new(), sort: 0, showing_nfts: true }
    }
}

impl FurniFilter {
    pub fn find(&self, query: &mut Query, item: &Item) -> Option<Match> {
        if !self.allows(item) {
            return None;
        }
        let names = [&*item.group.name, item.kind.map_or("", |k| &*k.name)];
        let details = [&*item.group.description, &*item.group.peek().data.chest_name];
        query.find_in(names, details)
    }

    fn allows(&self, item: &Item) -> bool {
        let main = match self.main {
            MainFilter::FloorItems => !item.group.wall,
            MainFilter::WallItems => item.group.wall && !item.is_room_layout(),
            MainFilter::RoomLayout => item.is_room_layout(),
            _ => true,
        };
        main && self.passes_type(item) && (self.showing_nfts || !item.is_nft())
    }

    fn passes_type(&self, item: &Item) -> bool {
        if self.kind == ANY {
            return true;
        }
        match self.main {
            MainFilter::Others => item.matches_other(&self.kind),
            m if m.is_attribute() => item.attribute(m).trim().to_lowercase() == self.kind,
            _ => item.matches_type(&self.kind),
        }
    }

    pub fn compare(&self, a: &Group, b: &Group) -> Ordering {
        let names = locale_cmp(&a.name, &b.name);
        let order = match SORTS.get(self.sort).map_or("classic", |s| s.0) {
            "newest" => b.creation.cmp(&a.creation),
            "oldest" => a.creation.cmp(&b.creation),
            "most_owned" => b.items.len().cmp(&a.items.len()).then(names),
            "least_owned" => a.items.len().cmp(&b.items.len()).then(names),
            "name_za" => names.reverse(),
            _ => names,
        };
        b.unseen.cmp(&a.unseen).then(order)
    }

    pub fn sorted(&self) -> bool {
        self.sort != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{InventoryItem, StuffData};

    fn kind(class: &str, category: &str, line: &str) -> FurniType {
        serde_json::from_value(serde_json::json!({
            "id": 1, "classname": class, "category": category, "furniline": line, "cansiton": class.contains("chair"),
        }))
        .unwrap()
    }

    fn group(name: &str, wall: bool, category: i32, count: usize, creation: usize) -> Group {
        let item = InventoryItem {
            id: 1,
            wall,
            ref_id: 1,
            type_id: 1,
            category,
            data: StuffData::default(),
            recyclable: false,
            tradeable: true,
            groupable: true,
            sellable: true,
            expires_in: -1,
            rent_started: false,
            flat_id: -1,
            extra: 0,
        };
        Group { type_id: 1, wall, category, items: vec![item; count], name: name.into(), description: String::new(), creation, unseen: false }
    }

    #[test]
    fn main_and_type_filters_select_matching_groups() {
        let chair = kind("chair_norja", "chair", "norja");
        let nft = kind("nft_lamp", "lighting", "nft");
        let (g1, g2, g3) = (group("Chair", false, 1, 1, 0), group("Poster", true, 6, 1, 1), group("Wallpaper", true, WALL_PAPER, 1, 2));
        let items = [Item { group: &g1, kind: Some(&chair) }, Item { group: &g2, kind: Some(&nft) }, Item { group: &g3, kind: None }];
        let passes = |f: &FurniFilter, item: &Item| f.find(&mut Query::new(&f.text), item).is_some();
        let mut f = FurniFilter { main: MainFilter::WallItems, ..FurniFilter::default() };
        assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [false, true, false]);
        f.main = MainFilter::RoomLayout;
        assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [false, false, true]);
        f.main = MainFilter::All;
        f.kind = "sittable".into();
        assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [true, false, false]);
        f.kind = ANY.into();
        f.showing_nfts = false;
        assert!(!passes(&f, &items[1]));
        f.showing_nfts = true;
        f.main = MainFilter::Others;
        f.kind = "not_collectibles".into();
        assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [true, false, true]);
        f.main = MainFilter::All;
        f.kind = ANY.into();
        for typed in ["CHA", "chiar"] {
            f.text = typed.into();
            assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [true, false, false], "{typed}");
        }
        f.text = "wallpaper".into();
        assert_eq!(items.iter().map(|i| passes(&f, i)).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn attribute_types_are_distinct_sorted_and_labelled() {
        let (a, b) = (kind("chair_a", "chair", "Norja"), kind("table_b", "table", "iced"));
        let (g1, g2) = (group("A", false, 1, 1, 0), group("B", false, 1, 1, 1));
        let ids = type_ids(MainFilter::Design, [Item { group: &g1, kind: Some(&a) }, Item { group: &g2, kind: Some(&b) }].into_iter());
        assert_eq!(ids, ["any", "iced", "norja"]);
        assert_eq!(type_label(MainFilter::Design, "pura_lux", |_| None), "Pura lux");
        assert_eq!(type_label(MainFilter::Others, "not_ltd", |_| None), "Not limited editions");
        assert_eq!(type_ids(MainFilter::RoomLayout, std::iter::empty()), ["any", "floors", "wallpapers", "landscape"]);
    }

    #[test]
    fn sorts_by_count_then_name() {
        let groups = [group("b", false, 1, 1, 0), group("A", false, 1, 3, 1), group("c", false, 1, 1, 2)];
        let mut f = FurniFilter { sort: 3, ..FurniFilter::default() };
        let order = |f: &FurniFilter| {
            let mut v: Vec<&Group> = groups.iter().collect();
            v.sort_by(|a, b| f.compare(a, b));
            v.iter().map(|g| g.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(order(&f), ["A", "b", "c"]);
        f.sort = 4;
        assert_eq!(order(&f), ["b", "c", "A"]);
        f.sort = 1;
        assert_eq!(order(&f), ["c", "A", "b"]);
        f.sort = 6;
        assert_eq!(order(&f), ["c", "b", "A"]);
    }
}
