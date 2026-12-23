use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{Friend, FriendChange, StuffData, TradeItem, TradeOffer, TradingAccept, TradingClose, TradingItemList, TradingOpen, write_friend_update};
use proto::wire::Reader;

use super::room::{DemoRoom, Sink};
use super::token_trading::DemoTokens;

const ME: i32 = 1;
const PARTNER: i32 = 2;
const PARTNER_INDEX: i32 = 2;
const PARTNER_OFFER: [(i32, &str); 3] = [(9001, "chair_polyfon"), (9002, "chair_polyfon"), (9003, "rare_icecream*1")];
const CREATED: (i32, i32, i32) = (12, 6, 2024);
pub const TRADE_COMMAND: &str = ":trade";
const SCAM_COMMAND: &str = ":scamtrade";
const LOOK_ALIKE: (i32, &str) = (990, "A1ma");
const PARTNER_COINS: i32 = 40;
const LIMITED: &str = "rare_icecream*1";
const LIMITED_SERIAL: (i32, i32) = (7, 250);
const HANDLED: [&str; 13] = [
    "OpenTrading",
    "AddItemToTrade",
    "AddItemsToTrade",
    "RemoveItemFromTrade",
    "AcceptTrading",
    "UnacceptTrading",
    "ConfirmAcceptTrading",
    "ConfirmDeclineTrading",
    "CloseTrading",
    "GetNftTradeInventory",
    "AddNftToTrade",
    "RemoveNftFromTrade",
    "SilverFee",
];

#[derive(Clone)]
pub struct DemoTrading {
    open: bool,
    offered: Vec<i32>,
    partner_stock: Vec<(i32, FurniType)>,
    partner: Vec<TradeItem>,
    tokens: DemoTokens,
}

fn trade_item(id: i32, type_id: i32, wall: bool) -> TradeItem {
    TradeItem {
        id,
        wall,
        ref_id: id,
        type_id,
        category: 1,
        groupable: true,
        data: StuffData { state: "0".into(), ..StuffData::default() },
        created: CREATED,
        extra: 0,
    }
}

impl DemoTrading {
    pub fn new(furnidata: &Furnidata) -> Self {
        let partner_stock = PARTNER_OFFER.iter().filter_map(|&(id, class)| furnidata.find_floor(class).map(|f| (id, f.clone()))).collect();
        Self { open: false, offered: Vec::new(), partner_stock, partner: Vec::new(), tokens: DemoTokens::new(furnidata) }
    }

    pub fn handles(name: &str) -> bool {
        HANDLED.contains(&name)
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "OpenTrading" => {
                if r.int().unwrap_or(-1) != PARTNER_INDEX {
                    return Ok(());
                }
                self.start(out, room)
            }
            name if DemoTokens::handles(name) => self.tokens.handle(out, name, r),
            _ if !self.open => Ok(()),
            "AddItemToTrade" => {
                self.offer(room, &[r.int().unwrap_or(-1)]);
                self.send_items(out, room)
            }
            "AddItemsToTrade" => {
                let ids: Vec<i32> = (0..r.int().unwrap_or(0).max(0)).map(|_| r.int().unwrap_or(-1)).collect();
                self.offer(room, &ids);
                self.send_items(out, room)
            }
            "RemoveItemFromTrade" => {
                let id = r.int().unwrap_or(-1);
                self.offered.retain(|&o| o != id);
                self.send_items(out, room)
            }
            "AcceptTrading" => {
                for user_id in [ME, PARTNER] {
                    out.send("TradingAccept", |w| TradingAccept { user_id, accepts: true }.write(w))?;
                }
                out.send("TradingConfirmation", |_| {})
            }
            "UnacceptTrading" => out.send("TradingAccept", |w| TradingAccept { user_id: ME, accepts: false }.write(w)),
            "ConfirmAcceptTrading" => {
                self.open = false;
                out.send("TradingCompleted", |_| {})?;
                self.exchange(out, room)
            }
            _ => {
                self.open = false;
                out.send("TradingClose", |w| TradingClose { user_id: ME, reason: 0 }.write(w))
            }
        }
    }

    pub fn command(&mut self, out: &mut impl Sink, room: &DemoRoom, text: &str) -> Result<bool, String> {
        match text {
            TRADE_COMMAND => {}
            SCAM_COMMAND => {
                let friend = Friend { id: LOOK_ALIKE.0, name: LOOK_ALIKE.1.into(), ..Friend::default() };
                out.send("FriendListUpdate", |w| write_friend_update(w, &[FriendChange::Added(friend.clone())]))?;
            }
            _ => return Ok(false),
        }
        self.start(out, room)?;
        Ok(true)
    }

    /// The other one closes the trade.
    pub fn leave(&mut self, out: &mut impl Sink) -> Result<(), String> {
        if !std::mem::take(&mut self.open) {
            return Ok(());
        }
        out.send("TradingClose", |w| TradingClose { user_id: PARTNER, reason: 0 }.write(w))
    }

    fn start(&mut self, out: &mut impl Sink, room: &DemoRoom) -> Result<(), String> {
        self.open = true;
        self.offered.clear();
        self.partner = self.partner_stock.iter().map(|(id, kind)| self.partner_item(*id, kind)).collect();
        let open = TradingOpen { user_id: ME, user_can_trade: true, other_user_id: PARTNER, other_user_can_trade: true };
        out.send("TradingOpen", |w| open.write(w))?;
        self.tokens.start();
        self.send_items(out, room)
    }

    fn partner_item(&self, id: i32, kind: &FurniType) -> TradeItem {
        let mut item = trade_item(id, kind.id, false);
        item.data.unique_serial = (*kind.classname == *LIMITED).then_some(LIMITED_SERIAL);
        item
    }

    fn exchange(&mut self, out: &mut impl Sink, room: &mut DemoRoom) -> Result<(), String> {
        for id in std::mem::take(&mut self.offered) {
            room.stock.retain(|s| s.id != id);
            out.send("FurniListRemove", |w| {
                w.int(id);
            })?;
        }
        self.partner.clear();
        for (_, kind) in &self.partner_stock {
            room.receive(out, kind, false, 1)?;
        }
        Ok(())
    }

    fn offer(&mut self, room: &DemoRoom, ids: &[i32]) {
        for &id in ids {
            if room.stock.iter().any(|s| s.id == id) && !self.offered.contains(&id) {
                self.offered.push(id);
            }
        }
    }

    fn send_items(&self, out: &mut impl Sink, room: &DemoRoom) -> Result<(), String> {
        let own: Vec<TradeItem> = self
            .offered
            .iter()
            .filter_map(|id| room.stock.iter().find(|s| s.id == *id))
            .map(|s| trade_item(s.id, s.kind.id, s.wall))
            .collect();
        let list = TradingItemList {
            first: TradeOffer { user_id: ME, num_items: own.len() as i32, items: own, num_credits: 0 },
            second: TradeOffer { user_id: PARTNER, num_items: self.partner.len() as i32, items: self.partner.clone(), num_credits: PARTNER_COINS },
        };
        out.send("TradingItemList", |w| list.write(w))
    }
}
