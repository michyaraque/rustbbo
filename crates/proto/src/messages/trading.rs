use super::StuffData;
use super::users::{Outgoing, empty_message, user_id_message};
use crate::wire::{Reader, WireResult, Writer};

const WALL_ITEM: &str = "I";
const FLOOR_ITEM: &str = "S";

user_id_message!(AddItemToTrade, RemoveItemFromTrade);

empty_message!(AcceptTrading, UnacceptTrading, ConfirmAcceptTrading, ConfirmDeclineTrading, CloseTrading);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddItemsToTrade(pub Vec<i32>);

impl Outgoing for AddItemsToTrade {
    const NAME: &'static str = "AddItemsToTrade";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for id in &self.0 {
            w.int(*id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradingOpen {
    pub user_id: i32,
    pub user_can_trade: bool,
    pub other_user_id: i32,
    pub other_user_can_trade: bool,
}

impl TradingOpen {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, user_can_trade: r.int()? == 1, other_user_id: r.int()?, other_user_can_trade: r.int()? == 1 })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.user_can_trade.into()).int(self.other_user_id).int(self.other_user_can_trade.into());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeOpenFailed {
    pub reason: i32,
    pub other_user_name: String,
}

impl TradeOpenFailed {
    pub const YOU_ARE_ALREADY_TRADING: i32 = 7;
    pub const OTHER_USER_ALREADY_TRADING: i32 = 8;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { reason: r.int()?, other_user_name: r.string()? })
    }

    pub fn already_trading(&self) -> bool {
        matches!(self.reason, Self::YOU_ARE_ALREADY_TRADING | Self::OTHER_USER_ALREADY_TRADING)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradingAccept {
    pub user_id: i32,
    pub accepts: bool,
}

impl TradingAccept {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, accepts: r.int()? > 0 })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.accepts.into());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradingClose {
    pub user_id: i32,
    pub reason: i32,
}

impl TradingClose {
    pub const COMMIT_ERROR: i32 = 1;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, reason: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.reason);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TradeItem {
    pub id: i32,
    pub wall: bool,
    pub ref_id: i32,
    pub type_id: i32,
    pub category: i32,
    pub groupable: bool,
    pub data: StuffData,
    pub created: (i32, i32, i32),
    pub extra: i32,
}

impl TradeItem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, kind, ref_id, type_id, category, groupable) =
            (r.int()?, r.string()?.to_uppercase(), r.int()?, r.int()?, r.int()?, r.bool()?);
        let data = StuffData::parse(r)?;
        let created = (r.int()?, r.int()?, r.int()?);
        let extra = if kind == FLOOR_ITEM { r.int()? } else { -1 };
        Ok(Self { id, wall: kind == WALL_ITEM, ref_id, type_id, category, groupable, data, created, extra })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(if self.wall { WALL_ITEM } else { FLOOR_ITEM }).int(self.ref_id).int(self.type_id).int(self.category);
        w.bool(self.groupable).int(0).str(&self.data.state);
        w.int(self.created.0).int(self.created.1).int(self.created.2);
        if !self.wall {
            w.int(self.extra);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TradeOffer {
    pub user_id: i32,
    pub items: Vec<TradeItem>,
    pub num_items: i32,
    pub num_credits: i32,
}

impl TradeOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let user_id = r.int()?;
        let items = (0..r.int()?.max(0)).map(|_| TradeItem::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { user_id, items, num_items: r.int()?, num_credits: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.items.len() as i32);
        for item in &self.items {
            item.write(w);
        }
        w.int(self.num_items).int(self.num_credits);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TradingItemList {
    pub first: TradeOffer,
    pub second: TradeOffer,
}

impl TradingItemList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { first: TradeOffer::parse(r)?, second: TradeOffer::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.first.write(w);
        self.second.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn item(id: i32, wall: bool) -> TradeItem {
        TradeItem {
            id,
            wall,
            ref_id: id + 100,
            type_id: 40,
            category: 1,
            groupable: true,
            data: StuffData { state: "2".into(), unique_serial: None, chest_name: String::new(), values: Default::default() },
            created: (3, 4, 2020),
            extra: if wall { -1 } else { 7 },
        }
    }

    #[test]
    fn item_list_round_trips_both_offers() {
        let list = TradingItemList {
            first: TradeOffer { user_id: 1, items: vec![item(10, false), item(11, true)], num_items: 2, num_credits: 0 },
            second: TradeOffer { user_id: 2, items: vec![], num_items: 0, num_credits: 5 },
        };
        let b = body(|w| list.write(w));
        assert_eq!(TradingItemList::parse(&mut Reader::new(&b)).unwrap(), list);
    }

    #[test]
    fn open_and_accept_flags() {
        let b = body(|w| {
            w.int(1).int(1).int(2).int(0);
        });
        let open = TradingOpen::parse(&mut Reader::new(&b)).unwrap();
        assert!(open.user_can_trade && !open.other_user_can_trade);
        let b = body(|w| {
            w.int(2).int(3);
        });
        assert_eq!(TradingAccept::parse(&mut Reader::new(&b)).unwrap(), TradingAccept { user_id: 2, accepts: true });
    }

    #[test]
    fn add_items_writes_count_then_ids() {
        let b = body(|w| AddItemsToTrade(vec![4, 5]).write(w));
        let mut r = Reader::new(&b);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.int().unwrap()), (2, 4, 5));
    }
}
