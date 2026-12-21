use super::{ChestItemType, Outgoing, StuffData};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq)]
pub struct ChestStorage {
    pub id: i32,
    pub lock_state: i32,
    pub transaction_id: i64,
    pub item_type: ChestItemType,
    pub groupable: bool,
    pub special_type: i32,
    pub data: StuffData,
    pub extra: i32,
}

impl ChestStorage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, lock_state, transaction_id) = (r.int()?, r.int()?, r.long()?);
        let item_type = ChestItemType::parse(r)?;
        let (groupable, special_type, data) = (r.bool()?, r.int()?, StuffData::parse(r)?);
        let extra = if item_type.is_wall_item { 0 } else { r.int()? };
        Ok(Self { id, lock_state, transaction_id, item_type, groupable, special_type, data, extra })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.lock_state).long(self.transaction_id);
        self.item_type.write(w);
        w.bool(self.groupable).int(self.special_type);
        self.data.write(w);
        if !self.item_type.is_wall_item {
            w.int(self.extra);
        }
    }
}

fn storages(r: &mut Reader) -> WireResult<Vec<ChestStorage>> {
    (0..r.int()?.max(0)).map(|_| ChestStorage::parse(r)).collect()
}

fn write_storages(w: &mut Writer, storages: &[ChestStorage]) {
    w.int(storages.len() as i32);
    for storage in storages {
        storage.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoinsChestContents {
    pub chest_id: i32,
    pub coins: i32,
    pub update: bool,
}

impl CoinsChestContents {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, coins: r.int()?, update: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).int(self.coins).bool(self.update);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemsChestContentsChunk {
    pub chest_id: i32,
    pub total_fragments: i32,
    pub fragment: i32,
    pub storages: Vec<ChestStorage>,
}

impl ItemsChestContentsChunk {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, total_fragments: r.int()?, fragment: r.int()?, storages: storages(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).int(self.total_fragments).int(self.fragment);
        write_storages(w, &self.storages);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemsChestContentsUpdated {
    pub chest_id: i32,
    pub removed: Vec<i32>,
    pub added: Vec<ChestStorage>,
}

impl ItemsChestContentsUpdated {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let chest_id = r.int()?;
        let removed = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { chest_id, removed, added: storages(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).int(self.removed.len() as i32);
        for id in &self.removed {
            w.int(*id);
        }
        write_storages(w, &self.added);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeChestResult {
    pub chest_id: i32,
    pub result: i32,
}

impl UpgradeChestResult {
    pub const SUCCESS: i32 = 0;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, result: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestPreferencesUpdated {
    pub chest_id: i32,
    pub notifications: bool,
}

impl ChestPreferencesUpdated {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, notifications: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetChestOptions {
    pub chest_id: i32,
    pub locked: bool,
    pub auto_lock: bool,
    pub capacity: i32,
}

impl SetChestOptions {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, locked: r.bool()?, auto_lock: r.bool()?, capacity: r.int()? })
    }
}

impl Outgoing for SetChestOptions {
    const NAME: &'static str = "SetChestOptions";
    fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).bool(self.locked).bool(self.auto_lock).int(self.capacity);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetChestPreferences {
    pub chest_id: i32,
    pub name: String,
    pub description: String,
    pub everyone_can_open: bool,
    pub everyone_can_donate: bool,
    pub state_mode: i32,
    pub preview_mode: i32,
    pub preview_amount: i32,
    pub wired_enabled: bool,
}

impl SetChestPreferences {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            chest_id: r.int()?,
            name: r.string()?,
            description: r.string()?,
            everyone_can_open: r.bool()?,
            everyone_can_donate: r.bool()?,
            state_mode: r.int()?,
            preview_mode: r.int()?,
            preview_amount: r.int()?,
            wired_enabled: r.bool()?,
        })
    }
}

impl Outgoing for SetChestPreferences {
    const NAME: &'static str = "SetChestPreferences";
    fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).str(&self.name).str(&self.description).bool(self.everyone_can_open).bool(self.everyone_can_donate);
        w.int(self.state_mode).int(self.preview_mode).int(self.preview_amount).bool(self.wired_enabled);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetChestNotificationPreferences {
    pub chest_id: i32,
    pub mode: i32,
    pub chest_full: bool,
    pub donation: bool,
    pub someone_withdraws: bool,
    pub chest_empty: bool,
    pub wired_transaction: bool,
}

impl SetChestNotificationPreferences {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            chest_id: r.int()?,
            mode: r.int()?,
            chest_full: r.bool()?,
            donation: r.bool()?,
            someone_withdraws: r.bool()?,
            chest_empty: r.bool()?,
            wired_transaction: r.bool()?,
        })
    }
}

impl Outgoing for SetChestNotificationPreferences {
    const NAME: &'static str = "SetChestNotificationPreferences";
    fn write(&self, w: &mut Writer) {
        w.int(self.chest_id).int(self.mode).bool(self.chest_full).bool(self.donation);
        w.bool(self.someone_withdraws).bool(self.chest_empty).bool(self.wired_transaction);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawItemsFromChest {
    pub chest_id: i32,
    pub item_type: ChestItemType,
    pub amount: i32,
}

impl WithdrawItemsFromChest {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { chest_id: r.int()?, item_type: ChestItemType::parse(r)?, amount: r.int()? })
    }
}

impl Outgoing for WithdrawItemsFromChest {
    const NAME: &'static str = "WithdrawItemsFromChest";
    fn write(&self, w: &mut Writer) {
        w.int(self.chest_id);
        self.item_type.write(w);
        w.int(self.amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl Fn(&mut Writer)) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 1);
        f(&mut w);
        w.finish();
        bytes[6..].to_vec()
    }

    fn storage(id: i32, wall: bool) -> ChestStorage {
        ChestStorage {
            id,
            lock_state: 0,
            transaction_id: 1 << 33,
            item_type: ChestItemType { is_wall_item: wall, type_id: 7, legacy_poster_id: String::new() },
            groupable: true,
            special_type: 1,
            data: StuffData { state: "0".into(), ..StuffData::default() },
            extra: if wall { 0 } else { 5 },
        }
    }

    #[test]
    fn only_floor_items_carry_the_extra_number() {
        let chunk = ItemsChestContentsChunk { chest_id: 3, total_fragments: 1, fragment: 0, storages: vec![storage(1, false), storage(2, true)] };
        let bytes = body(|w| chunk.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!(ItemsChestContentsChunk::parse(&mut r).unwrap(), chunk);
        assert_eq!(r.remaining(), 0);
        let updated = ItemsChestContentsUpdated { chest_id: 3, removed: vec![1, 2], added: vec![storage(4, true)] };
        let bytes = body(|w| updated.write(w));
        assert_eq!(ItemsChestContentsUpdated::parse(&mut Reader::new(&bytes)).unwrap(), updated);
    }

    #[test]
    fn composers_are_read_back() {
        let preferences = SetChestPreferences {
            chest_id: 3,
            name: "Prizes".into(),
            description: "Take one".into(),
            everyone_can_open: true,
            everyone_can_donate: false,
            state_mode: 1,
            preview_mode: 2,
            preview_amount: 4,
            wired_enabled: true,
        };
        let bytes = body(|w| preferences.write(w));
        assert_eq!(SetChestPreferences::parse(&mut Reader::new(&bytes)).unwrap(), preferences);
        let withdraw = WithdrawItemsFromChest { chest_id: 3, item_type: storage(1, false).item_type, amount: 2 };
        let bytes = body(|w| withdraw.write(w));
        assert_eq!(WithdrawItemsFromChest::parse(&mut Reader::new(&bytes)).unwrap(), withdraw);
    }
}
