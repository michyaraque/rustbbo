use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{InventoryItem, StuffData, StuffValues};

use super::room::{DemoRoom, Furni, Sink};
use super::special::Stuff;

const TRAX_SONG: i32 = 8;
const FURNI_CHEST: i32 = 24;
const PET_PRODUCTS: std::ops::RangeInclusive<i32> = 13..=22;
const CHEST_COUNT: &str = "12";
const LIMITED: &str = "rare_dragonlamp*8";
const LIMITED_SERIAL: (i32, i32) = (12, 100);
const RARE: &str = "chair_norja*2";
const RARITY: &str = "4";
const RENTED: [(&str, i32, bool); 3] = [("divider_nor1", 604_800, false), ("divider_nor2", 432_000, true), ("divider_nor3", 7_200, true)];
const GIFT: &str = "present_wrap*";
const WRAPPINGS: [i32; 6] = [1010, 5003, 8010, 3007, 2, 6001];
const BADGE_DISPLAY: &str = "badge_display";
const DISPLAYED: [&str; 4] = ["0", "ACH_Login5", "Alma", "21-12-2026"];
const STOCK: [(&str, usize); 17] = [
    (BADGE_DISPLAY, 1),
    ("hween13_roombg", 1),
    ("present_wrap*1", 2),
    ("present_wrap*5", 2),
    ("present_wrap*9", 2),
    ("divider_nor1", 1),
    ("divider_nor2", 1),
    ("divider_nor3", 1),
    ("wf_storage_furni2", 1),
    ("chair_norja*4", 3),
    ("table_norja_med*3", 1),
    ("plant_big_cactus", 2),
    ("rare_dragonlamp*8", 1),
    ("bed_polyfon*2", 1),
    ("chair_norja*2", 2),
    ("classic1_pillar", 1),
    ("nft_hologram1", 1),
];
const GUILD_STOCK: [(&str, usize); 7] = [
    ("gld_pennant", 1),
    ("gld_gate", 1),
    ("gld_badgewall_tall", 1),
    ("gld_wall_tall", 1),
    ("gld_hangflag1", 1),
    ("gld_hangflag2", 1),
    ("army_c15_groupflag", 1),
];
pub(super) const GUILD_VALUES: [&str; 5] = ["0", "7", "b01014s01024", "FFD601", "E8E8E8"];
const POSTER: &str = "poster";
const POSTER_CATEGORY: i32 = 6;
const PRESENT_CATEGORY: i32 = 9;
const FLAGS: [&str; 3] = ["500", "502", "504"];
const WALL_STOCK: [(&str, usize); 5] =
    [("wallmirror", 1), ("hc_wall_lamp", 2), ("post_it", 2), (super::camera::PHOTO_CLASS, 2), (POSTER, 3)];
const NOT_TRADEABLE: [&str; 1] = ["bed_polyfon*2"];
const RECYCLABLE: [&str; 4] = ["chair_norja*4", "chair_norja*2", "plant_big_cactus", "table_norja_med*3"];
const FIRST_ID: i32 = 5000;
const OWNED_FURNI: i32 = 1;
const CROWD_COPIES: usize = 3;
const FRAGMENT: usize = 1000;
pub const TOTAL: &str = "demo.stock";
const WALL_LOCATION: &str = ":w=";

#[derive(Clone)]
pub struct Stocked {
    pub id: i32,
    pub kind: FurniType,
    pub wall: bool,
    pub guild: bool,
}

pub fn initial(furnidata: &Furnidata) -> Vec<Stocked> {
    let floor = STOCK.iter().filter_map(|&(class, n)| furnidata.find_floor(class).map(|f| (f.clone(), n, false, false)));
    let guild = GUILD_STOCK.iter().filter_map(|&(class, n)| furnidata.find_floor(class).map(|f| (f.clone(), n, false, true)));
    let wall = WALL_STOCK.iter().filter_map(|&(class, n)| furnidata.find_wall(class).map(|f| (f.clone(), n, true, false)));
    floor
        .chain(guild)
        .chain(wall)
        .flat_map(|(f, n, wall, guild)| std::iter::repeat_n((f, wall, guild), n))
        .enumerate()
        .map(|(i, (kind, wall, guild))| Stocked { id: FIRST_ID + i as i32, kind, wall, guild })
        .collect()
}

pub fn crowd(furnidata: &Furnidata, stock: &mut Vec<Stocked>, total: usize) {
    let mut kinds: Vec<(&FurniType, bool)> = furnidata.types().collect();
    kinds.sort_unstable_by_key(|(kind, wall)| (*wall, kind.id));
    let missing = total.saturating_sub(stock.len());
    let first = stock.iter().map(|s| s.id + 1).max().unwrap_or(FIRST_ID);
    let added = kinds.iter().flat_map(|&kind| std::iter::repeat_n(kind, CROWD_COPIES)).take(missing).zip(first..);
    stock.extend(added.map(|((kind, wall), id)| Stocked { id, kind: kind.clone(), wall, guild: false }));
}

pub fn crowd_with(stock: &mut Vec<Stocked>, kind: &FurniType, count: usize) {
    let first = stock.iter().map(|s| s.id + 1).max().unwrap_or(FIRST_ID);
    stock.extend((first..).take(count).map(|id| Stocked { id, kind: kind.clone(), wall: false, guild: false }));
}

fn state(id: i32, f: &FurniType) -> String {
    match &*f.classname {
        super::camera::PHOTO_CLASS => super::camera::photo_data(id),
        POSTER => FLAGS[id as usize % FLAGS.len()].into(),
        _ => "0".into(),
    }
}

fn item(id: i32, f: &FurniType, wall: bool, guild: bool) -> InventoryItem {
    let data = StuffData {
        state: state(id, f),
        unique_serial: (*f.classname == *LIMITED).then_some(LIMITED_SERIAL),
        chest_name: String::new(),
        values: if guild {
            StuffValues::Strings(GUILD_VALUES.iter().map(|value| (*value).to_string()).collect())
        } else if f.special_type == FURNI_CHEST {
            StuffValues::Map(vec![("state".into(), "0".into()), ("contents_count".into(), CHEST_COUNT.into())])
        } else if *f.classname == *BADGE_DISPLAY {
            StuffValues::Strings(DISPLAYED.map(str::to_string).to_vec())
        } else if *f.classname == *RARE {
            StuffValues::Map(vec![("state".into(), "0".into()), ("rarity".into(), RARITY.into())])
        } else {
            StuffValues::default()
        },
    };
    let (_, expires_in, rent_started) = RENTED.into_iter().find(|(class, ..)| *f.classname == **class).unwrap_or(("", -1, false));
    InventoryItem {
        id,
        wall,
        ref_id: id,
        type_id: f.id,
        category: if guild {
            17
        } else if *f.classname == *super::music::SONG_DISK {
            TRAX_SONG
        } else if *f.classname == *POSTER {
            POSTER_CATEGORY
        } else if f.classname.starts_with(GIFT) {
            PRESENT_CATEGORY
        } else if f.special_type == FURNI_CHEST || PET_PRODUCTS.contains(&f.special_type) {
            f.special_type
        } else {
            1
        },
        data,
        recyclable: RECYCLABLE.contains(&&*f.classname),
        tradeable: !NOT_TRADEABLE.contains(&&*f.classname),
        groupable: *f.classname != *super::music::SONG_DISK && !f.classname.starts_with(GIFT),
        sellable: true,
        expires_in,
        rent_started,
        flat_id: -1,
        extra: match &*f.classname {
            super::music::SONG_DISK => super::music::song_of(id),
            class if class.starts_with(GIFT) => WRAPPINGS[id as usize % WRAPPINGS.len()],
            _ => 0,
        },
    }
}

impl DemoRoom {
    pub fn send_inventory(&self, out: &mut impl Sink) -> Result<(), String> {
        let fragments: Vec<&[Stocked]> = if self.stock.is_empty() { vec![&[]] } else { self.stock.chunks(FRAGMENT).collect() };
        for (index, fragment) in fragments.iter().enumerate() {
            out.send("FurniList", |w| {
                w.int(fragments.len() as i32).int(index as i32).int(fragment.len() as i32);
                for s in *fragment {
                    item(s.id, &s.kind, s.wall, s.guild).write(w);
                }
            })?;
        }
        Ok(())
    }

    pub fn receive(&mut self, out: &mut impl Sink, kind: &FurniType, wall: bool, count: usize) -> Result<(), String> {
        let first = self.stock.iter().map(|s| s.id + 1).max().unwrap_or(FIRST_ID);
        let added: Vec<Stocked> =
            (0..count).map(|i| Stocked { id: first + i as i32, kind: kind.clone(), wall, guild: false }).collect();
        out.send("FurniListAddOrUpdate", |w| {
            w.int(added.len() as i32);
            for s in &added {
                item(s.id, &s.kind, s.wall, s.guild).write(w);
            }
        })?;
        self.stock.extend(added);
        Ok(())
    }

    pub fn announce_new(&self, out: &mut impl Sink, owned_before: usize) -> Result<(), String> {
        let fresh = self.stock.get(owned_before..).unwrap_or_default();
        out.send("UnseenItems", |w| {
            w.int(1).int(OWNED_FURNI).int(fresh.len() as i32);
            for item in fresh {
                w.int(item.id);
            }
        })
    }

    pub fn receive_as(&mut self, out: &mut impl Sink, kind: &FurniType, wall: bool, id: i32) -> Result<(), String> {
        out.send("FurniListAddOrUpdate", |w| {
            w.int(1);
            item(id, kind, wall, false).write(w);
        })?;
        self.stock.push(Stocked { id, kind: kind.clone(), wall, guild: false });
        Ok(())
    }

    pub fn place_from_stock(&mut self, out: &mut impl Sink, command: &str) -> Result<(), String> {
        if let Some((id, location)) = command.split_once(' ').filter(|(_, rest)| rest.starts_with(WALL_LOCATION)) {
            return self.hang_from_stock(out, id.parse().unwrap_or(-1), location);
        }
        let mut parts = command.split(' ').map(|p| p.parse::<i32>().unwrap_or(-1));
        let (Some(id), Some(x), Some(y), Some(dir)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Ok(()) };
        let Some(i) = self.stock.iter().position(|s| s.id == id && !s.wall) else { return Ok(()) };
        if self.map.get(x, y) < 0 || self.furni.iter().any(|f| f.covers(x, y) && !f.stand) {
            return Ok(());
        }
        let stock = self.stock.remove(i);
        let kind = stock.kind;
        let mut placed = Furni::of(&kind, x, y, self.floor(x, y), dir, "0");
        if stock.guild {
            placed.stuff = Stuff::Strings(&GUILD_VALUES);
        } else if *kind.classname == *LIMITED {
            placed.stuff = Stuff::Limited { serial: LIMITED_SERIAL.0, series: LIMITED_SERIAL.1 };
        } else if *kind.classname == *RARE {
            placed.stuff = Stuff::Map(vec![("state".into(), "0".into()), ("rarity".into(), RARITY.into())]);
        }
        self.furni.push(placed);
        let index = self.furni.len() - 1;
        let f = &self.furni[index];
        out.send("ObjectAdd", |w| {
            Self::object(w, index, f);
            w.str("Demo");
        })?;
        out.send("FurniListRemove", |w| {
            w.int(id);
        })
    }

    pub fn move_wall_item(&mut self, out: &mut impl Sink, id: i32, location: &str) -> Result<(), String> {
        let Some(entry) = self.wall.get_mut((id - 2000).max(0) as usize) else { return Ok(()) };
        entry.1 = location.to_string();
        let (type_id, state) = (entry.0, entry.2.clone());
        out.send("ItemUpdate", |w| {
            w.str(&id.to_string()).int(type_id).str(location).str(&state).int(-1).int(2).int(1);
        })
    }

    pub fn hang_note(&mut self, out: &mut impl Sink, id: i32, location: &str, color: &str) -> Result<Option<i32>, String> {
        let Some(i) = self.stock.iter().position(|s| s.id == id && s.wall) else { return Ok(None) };
        let kind = self.stock.remove(i).kind;
        let wall_id = 2000 + self.wall.len() as i32;
        self.wall.push((kind.id, location.to_string(), color.to_string()));
        out.send("ItemAdd", |w| {
            w.str(&wall_id.to_string()).int(kind.id).str(location).str(color).int(-1).int(2).int(1).str("Demo");
        })?;
        Ok(Some(wall_id))
    }

    fn hang_from_stock(&mut self, out: &mut impl Sink, id: i32, location: &str) -> Result<(), String> {
        let Some(i) = self.stock.iter().position(|s| s.id == id && s.wall) else { return Ok(()) };
        let kind = self.stock.remove(i).kind;
        let wall_id = 2000 + self.wall.len() as i32;
        let state = state(id, &kind);
        self.wall.push((kind.id, location.to_string(), state.clone()));
        out.send("ItemAdd", |w| {
            w.str(&wall_id.to_string()).int(kind.id).str(location).str(&state).int(-1).int(2).int(1).str("Demo");
        })?;
        out.send("FurniListRemove", |w| {
            w.int(id);
        })
    }
}
