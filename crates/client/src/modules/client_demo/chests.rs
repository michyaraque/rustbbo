use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{
    ChestItemType, ChestStorage, CoinsChestContents, ItemsChestContentsChunk, ItemsChestContentsUpdated, SetChestNotificationPreferences,
    SetChestOptions, SetChestPreferences, StuffData, WithdrawItemsFromChest,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};
use super::special::Stuff;

const FLOOR: [(&str, i32, i32); 2] = [("wf_storage_furni1", 5, 5), ("wf_storage_coins1", 6, 5)];
const CONTENTS: [(&str, usize); 6] =
    [("chair_norja", 5), ("table_norja_med", 1), ("rare_dragonlamp*1", 2), ("plant_big_cactus", 1), ("bed_polyfon", 1), ("bottle", 3)];
const FIRST_STORAGE: i32 = 9000;
const LIMITED_SERIAL: (i32, i32) = (37, 250);
const START_COINS: i32 = 42;
const DEPOSIT_COINS: i32 = 10;
const FRAGMENT: usize = 6;

pub const HANDLED: [&str; 9] = [
    "OpenChestAndGetContents",
    "SetChestOptions",
    "SetChestPreferences",
    "SetChestNotificationPreferences",
    "WithdrawCoinsFromChest",
    "WithdrawItemsFromChest",
    "WithdrawAllFromChest",
    "UpgradeChest",
    "StartAddingToChest",
];

pub fn floor(furnidata: &Furnidata) -> impl Iterator<Item = Furni> + '_ {
    FLOOR.iter().filter_map(|&(class, x, y)| {
        let mut furni = Furni::of(furnidata.find_floor(class)?, x, y, 0.0, 2, "0");
        let values = [
            ("state", "1"),
            ("locked", "0"),
            ("auto_lock", "0"),
            ("capacity", "100"),
            ("capacity_level", "0"),
            ("contents_count", "0"),
            ("chest_name", ""),
            ("chest_desc", ""),
            ("everyone_can_open", "1"),
            ("everyone_can_donate", "0"),
            ("state_control_mode", "0"),
            ("is_wired_enabled", "1"),
            ("notify_mode", "0"),
            ("preview_mode", "1"),
            ("preview_amount", "3"),
            ("visuals", ""),
        ];
        furni.stuff = Stuff::Map(values.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect());
        Some(furni)
    })
}

#[derive(Clone, Default)]
pub struct DemoChests {
    ids: Vec<i32>,
    storages: Vec<ChestStorage>,
    coins: i32,
    next: i32,
}

fn storage(id: i32, kind: &FurniType, limited: bool) -> ChestStorage {
    let unique_serial = limited.then_some(LIMITED_SERIAL);
    ChestStorage {
        id,
        lock_state: 0,
        transaction_id: 0,
        item_type: ChestItemType { is_wall_item: false, type_id: kind.id, legacy_poster_id: String::new() },
        groupable: !limited,
        special_type: 1,
        data: StuffData { state: "0".into(), unique_serial, ..StuffData::default() },
        extra: 0,
    }
}

fn set(room: &mut DemoRoom, id: i32, values: &[(&str, String)]) {
    if let Some(Stuff::Map(map)) = room.stuff_mut(id) {
        for (key, value) in values {
            if let Some(entry) = map.iter_mut().find(|(k, _)| k == key) {
                entry.1.clone_from(value);
            }
        }
    }
}

fn level(room: &mut DemoRoom, id: i32) -> i32 {
    let Some(Stuff::Map(map)) = room.stuff_mut(id) else { return 0 };
    map.iter().find(|(k, _)| k == "capacity_level").and_then(|(_, v)| v.parse().ok()).unwrap_or(0)
}

fn bit(on: bool) -> String {
    i32::from(on).to_string()
}

impl DemoChests {
    pub fn new(furnidata: &Furnidata, room: &mut DemoRoom) -> Self {
        let ids = FLOOR.iter().filter_map(|&(class, ..)| room.find(furnidata.find_floor(class)?.id)).collect();
        let kinds = CONTENTS.iter().filter_map(|&(class, n)| furnidata.find_floor(class).map(|f| std::iter::repeat_n(f, n))).flatten();
        let storages: Vec<ChestStorage> = kinds.enumerate().map(|(i, f)| storage(FIRST_STORAGE + i as i32, f, i == 0)).collect();
        let next = FIRST_STORAGE + storages.len() as i32;
        let mut chests = Self { ids, storages, coins: START_COINS, next };
        chests.sync(room);
        chests
    }

    pub fn is_chest(&self, id: i32) -> bool {
        self.ids.contains(&id)
    }

    fn is_furni(&self, id: i32) -> bool {
        self.ids.first() == Some(&id)
    }

    fn sync(&mut self, room: &mut DemoRoom) {
        let mut shown: Vec<i32> = self.storages.iter().map(|s| s.item_type.type_id).collect();
        shown.dedup();
        let visuals = shown.iter().take(3).map(|id| format!("false,{id}")).collect::<Vec<_>>().join(";");
        for (index, &id) in self.ids.iter().enumerate() {
            let count = if index == 0 { self.storages.len() as i32 } else { self.coins };
            set(room, id, &[("contents_count", count.to_string()), ("visuals", visuals.clone())]);
        }
    }

    fn changed(&mut self, out: &mut impl Sink, room: &mut DemoRoom, id: i32) -> Result<(), String> {
        self.sync(room);
        room.send_data(out, id)
    }

    fn contents(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        if !self.is_furni(id) {
            return out.send("CoinsChestContents", |w| CoinsChestContents { chest_id: id, coins: self.coins, update: false }.write(w));
        }
        let total = self.storages.len().div_ceil(FRAGMENT).max(1);
        for fragment in 0..total {
            let storages = self.storages.chunks(FRAGMENT).nth(fragment).unwrap_or_default().to_vec();
            let chunk = ItemsChestContentsChunk { chest_id: id, total_fragments: total as i32, fragment: fragment as i32, storages };
            out.send("ItemsChestContentsChunk", |w| chunk.write(w))?;
        }
        Ok(())
    }

    fn update_items(&self, out: &mut impl Sink, id: i32, removed: Vec<i32>, added: Vec<ChestStorage>) -> Result<(), String> {
        let update = ItemsChestContentsUpdated { chest_id: id, removed, added };
        out.send("ItemsChestContentsUpdated", |w| update.write(w))
    }

    fn update_coins(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        out.send("CoinsChestContents", |w| CoinsChestContents { chest_id: id, coins: self.coins, update: true }.write(w))
    }

    fn preferences_saved(out: &mut impl Sink, id: i32, notifications: bool) -> Result<(), String> {
        out.send("ChestPreferencesUpdateSuccess", |w| {
            w.int(id).bool(notifications);
        })
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        let bad = |e: proto::wire::WireError| e.to_string();
        match name {
            "OpenChestAndGetContents" => self.contents(out, r.int().map_err(bad)?),
            "SetChestOptions" => {
                let o = SetChestOptions::parse(r).map_err(bad)?;
                set(room, o.chest_id, &[("locked", bit(o.locked)), ("auto_lock", bit(o.auto_lock)), ("capacity", o.capacity.to_string())]);
                self.changed(out, room, o.chest_id)
            }
            "SetChestPreferences" => {
                let p = SetChestPreferences::parse(r).map_err(bad)?;
                let values = [
                    ("chest_name", p.name),
                    ("chest_desc", p.description),
                    ("everyone_can_open", bit(p.everyone_can_open)),
                    ("everyone_can_donate", bit(p.everyone_can_donate)),
                    ("state_control_mode", p.state_mode.to_string()),
                    ("preview_mode", p.preview_mode.to_string()),
                    ("preview_amount", p.preview_amount.to_string()),
                    ("is_wired_enabled", bit(p.wired_enabled)),
                ];
                set(room, p.chest_id, &values);
                self.changed(out, room, p.chest_id)?;
                Self::preferences_saved(out, p.chest_id, false)
            }
            "SetChestNotificationPreferences" => {
                let p = SetChestNotificationPreferences::parse(r).map_err(bad)?;
                set(room, p.chest_id, &[("notify_mode", p.mode.to_string())]);
                self.changed(out, room, p.chest_id)?;
                Self::preferences_saved(out, p.chest_id, true)
            }
            "WithdrawCoinsFromChest" => {
                let (id, amount) = (r.int().map_err(bad)?, r.int().map_err(bad)?);
                self.coins -= amount.clamp(0, self.coins);
                self.update_coins(out, id)?;
                self.changed(out, room, id)
            }
            "WithdrawItemsFromChest" => {
                let m = WithdrawItemsFromChest::parse(r).map_err(bad)?;
                let matching = self.storages.iter().filter(|s| s.item_type == m.item_type).map(|s| s.id);
                let removed: Vec<i32> = matching.take(m.amount.max(0) as usize).collect();
                self.storages.retain(|s| !removed.contains(&s.id));
                self.update_items(out, m.chest_id, removed, Vec::new())?;
                self.changed(out, room, m.chest_id)
            }
            "WithdrawAllFromChest" => {
                let id = r.int().map_err(bad)?;
                if self.is_furni(id) {
                    let removed = std::mem::take(&mut self.storages).iter().map(|s| s.id).collect();
                    self.update_items(out, id, removed, Vec::new())?;
                } else {
                    self.coins = 0;
                    self.update_coins(out, id)?;
                }
                self.changed(out, room, id)
            }
            "UpgradeChest" => {
                let (id, amount) = (r.int().map_err(bad)?, r.int().map_err(bad)?);
                let next = level(room, id) + amount;
                set(room, id, &[("capacity_level", next.to_string())]);
                self.changed(out, room, id)?;
                out.send("UpgradeChestResult", |w| {
                    w.int(id).int(0);
                })
            }
            _ => {
                let id = r.int().map_err(bad)?;
                if self.is_furni(id) {
                    let Some(first) = room.stock.first().map(|s| s.kind.clone()) else { return Ok(()) };
                    let added = storage(self.next, &first, false);
                    self.next += 1;
                    self.storages.push(added.clone());
                    self.update_items(out, id, Vec::new(), vec![added])?;
                } else {
                    self.coins += DEPOSIT_COINS;
                    self.update_coins(out, id)?;
                }
                self.changed(out, room, id)
            }
        }
    }
}
