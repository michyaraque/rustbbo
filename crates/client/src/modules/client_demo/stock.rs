use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{InventoryItem, StuffData};

use super::room::{DemoRoom, Furni, Sink};

const STOCK: [(&str, usize); 14] = [
    ("chair_norja*4", 3),
    ("table_norja_med*3", 1),
    ("plant_big_cactus", 2),
    ("rare_dragonlamp*8", 1),
    ("bed_polyfon*2", 1),
    ("chair_norja*2", 2),
    ("gld_pennant", 1),
    ("gld_gate", 1),
    ("gld_badgewall_tall", 1),
    ("gld_wall_tall", 1),
    ("gld_hangflag1", 1),
    ("gld_hangflag2", 1),
    ("army_c15_groupflag", 1),
    ("classic1_pillar", 1),
];
const WALL_STOCK: [(&str, usize); 3] = [("wallmirror", 1), ("hc_wall_lamp", 2), ("post_it", 2)];
const NOT_TRADEABLE: [&str; 1] = ["bed_polyfon*2"];
const RECYCLABLE: [&str; 2] = ["chair_norja*4", "plant_big_cactus"];
const FIRST_ID: i32 = 5000;
const WALL_LOCATION: &str = ":w=";

#[derive(Clone)]
pub struct Stocked {
    pub id: i32,
    pub kind: FurniType,
    pub wall: bool,
}

pub fn initial(furnidata: &Furnidata) -> Vec<Stocked> {
    let floor = STOCK.iter().filter_map(|&(class, n)| furnidata.find_floor(class).map(|f| (f.clone(), n, false)));
    let wall = WALL_STOCK.iter().filter_map(|&(class, n)| furnidata.find_wall(class).map(|f| (f.clone(), n, true)));
    floor
        .chain(wall)
        .flat_map(|(f, n, wall)| std::iter::repeat_n((f, wall), n))
        .enumerate()
        .map(|(i, (kind, wall))| Stocked { id: FIRST_ID + i as i32, kind, wall })
        .collect()
}

fn item(id: i32, f: &FurniType, wall: bool) -> InventoryItem {
    InventoryItem {
        id,
        wall,
        ref_id: id,
        type_id: f.id,
        category: 1,
        data: StuffData { state: "0".into(), unique_serial: None, chest_name: String::new(), values: Default::default() },
        recyclable: RECYCLABLE.contains(&&*f.classname),
        tradeable: !NOT_TRADEABLE.contains(&&*f.classname),
        groupable: true,
        sellable: true,
        expires_in: -1,
        rent_started: false,
        flat_id: -1,
        extra: 0,
    }
}

impl DemoRoom {
    pub fn send_inventory(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("FurniList", |w| {
            w.int(1).int(0).int(self.stock.len() as i32);
            for s in &self.stock {
                item(s.id, &s.kind, s.wall).write(w);
            }
        })
    }

    pub fn receive(&mut self, out: &mut impl Sink, kind: &FurniType, wall: bool, count: usize) -> Result<(), String> {
        let first = self.stock.iter().map(|s| s.id + 1).max().unwrap_or(FIRST_ID);
        let added: Vec<Stocked> = (0..count).map(|i| Stocked { id: first + i as i32, kind: kind.clone(), wall }).collect();
        out.send("FurniListAddOrUpdate", |w| {
            w.int(added.len() as i32);
            for s in &added {
                item(s.id, &s.kind, s.wall).write(w);
            }
        })?;
        self.stock.extend(added);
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
        let kind = self.stock.remove(i).kind;
        let placed = Furni::of(&kind, x, y, self.floor(x, y), dir, "0");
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
        self.wall.push((kind.id, location.to_string(), "0".to_string()));
        out.send("ItemAdd", |w| {
            w.str(&wall_id.to_string()).int(kind.id).str(location).str("0").int(-1).int(2).int(1).str("Demo");
        })?;
        out.send("FurniListRemove", |w| {
            w.int(id);
        })
    }
}
