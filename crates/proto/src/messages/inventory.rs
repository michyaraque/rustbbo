use crate::wire::{Reader, WireResult, Writer};

use super::StuffData;

const FLOOR: &str = "S";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InventoryItem {
    pub id: i32,
    pub wall: bool,
    pub ref_id: i32,
    pub type_id: i32,
    pub category: i32,
    pub data: StuffData,
    pub recyclable: bool,
    pub tradeable: bool,
    pub groupable: bool,
    pub sellable: bool,
    pub expires_in: i32,
    pub rent_started: bool,
    pub flat_id: i32,
    pub extra: i32,
}

impl InventoryItem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, kind, ref_id, type_id, category) = (r.int()?, r.string()?, r.int()?, r.int()?, r.int()?);
        let data = StuffData::parse(r)?;
        let (recyclable, tradeable, groupable, sellable) = (r.bool()?, r.bool()?, r.bool()?, r.bool()?);
        let (expires_in, rent_started, flat_id) = (r.int()?.max(-1), r.bool()?, r.int()?);
        let wall = kind != FLOOR;
        let extra = if wall {
            0
        } else {
            r.str()?;
            r.int()?
        };
        Ok(Self {
            id,
            wall,
            ref_id,
            type_id,
            category,
            data,
            recyclable,
            tradeable,
            groupable,
            sellable,
            expires_in,
            rent_started,
            flat_id,
            extra,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(if self.wall { "I" } else { FLOOR }).int(self.ref_id).int(self.type_id).int(self.category);
        self.data.write(w);
        w.bool(self.recyclable).bool(self.tradeable).bool(self.groupable).bool(self.sellable);
        w.int(self.expires_in).bool(self.rent_started).int(self.flat_id);
        if !self.wall {
            w.str("").int(self.extra);
        }
    }

    pub fn rented(&self) -> bool {
        self.expires_in > -1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FurniListFragment {
    pub total: i32,
    pub index: i32,
    pub items: Vec<InventoryItem>,
}

pub fn parse_furni_list(r: &mut Reader) -> WireResult<FurniListFragment> {
    let (total, index) = (r.int()?, r.int()?);
    Ok(FurniListFragment { total, index, items: parse_inventory_items(r)? })
}

pub fn parse_furni_list_removed(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn parse_inventory_items(r: &mut Reader) -> WireResult<Vec<InventoryItem>> {
    (0..r.int()?.max(0)).map(|_| InventoryItem::parse(r)).collect()
}
