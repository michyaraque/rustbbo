use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{InventoryItem, StuffData};

use super::room::{DemoRoom, Furni, Sink};

const STOCK: [(&str, usize); 6] = [
    ("chair_norja*4", 3),
    ("table_norja_med*3", 1),
    ("plant_big_cactus", 2),
    ("rare_dragonlamp*8", 1),
    ("bed_polyfon*2", 1),
    ("chair_norja*2", 2),
];
const FIRST_ID: i32 = 5000;

pub fn initial(furnidata: &Furnidata) -> Vec<(i32, FurniType)> {
    STOCK
        .iter()
        .filter_map(|&(class, n)| furnidata.find_floor(class).map(|f| (f.clone(), n)))
        .flat_map(|(f, n)| std::iter::repeat_n(f, n))
        .enumerate()
        .map(|(i, f)| (FIRST_ID + i as i32, f))
        .collect()
}

fn item(id: i32, f: &FurniType) -> InventoryItem {
    InventoryItem {
        id,
        wall: false,
        ref_id: id,
        type_id: f.id,
        category: 1,
        data: StuffData { state: "0".into(), unique_serial: None },
        recyclable: false,
        tradeable: true,
        groupable: true,
        sellable: false,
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
            for (id, f) in &self.stock {
                item(*id, f).write(w);
            }
        })
    }

    pub fn place_from_stock(&mut self, out: &mut impl Sink, command: &str) -> Result<(), String> {
        let mut parts = command.split(' ').map(|p| p.parse::<i32>().unwrap_or(-1));
        let (Some(id), Some(x), Some(y), Some(dir)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Ok(()) };
        let Some(i) = self.stock.iter().position(|(sid, _)| *sid == id) else { return Ok(()) };
        if self.map.get(x, y) < 0 || self.furni.iter().any(|f| f.covers(x, y) && !f.stand) {
            return Ok(());
        }
        let (_, kind) = self.stock.remove(i);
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
}
