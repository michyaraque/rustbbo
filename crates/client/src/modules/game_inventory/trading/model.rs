use proto::messages::{NftAsset, StuffData, TradeNftAssets, TradeOpenFailed, TradeSilver, TradingClose, TradingItemList};

use super::offer::{TradeGroup, item_group_key};
use super::tokens::{TokenStack, stack};

pub const MAX_ITEMS_TO_TRADE: usize = 9;
pub const MAX_ITEMS_IN_TRADE: usize = 1500;
const COUNTDOWN_TICKS: u32 = 3;
const COUNTDOWN_DELAY: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeState {
    #[default]
    Ready,
    Running,
    Countdown,
    Confirming,
    Confirmed,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    AddItem(i32),
    AddItems(Vec<i32>),
    RemoveItem(i32),
    AddTokens(Vec<i64>),
    RemoveToken(i64),
    Silver { raise: bool },
    Accept,
    Unaccept,
    ConfirmAccept,
    ConfirmDecline,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeAlert {
    Scam,
    OtherCancelled,
    AlreadyOpen,
    OpenFailed { reason: i32, other_user_name: String },
    CommitError,
    TooManyItems,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Send(Request),
    Alert(TradeAlert),
    OwnNotification(&'static str),
    OtherNotification(&'static str),
    Notice(&'static str),
    SubViewClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: TradeState,
    pub to: TradeState,
}

#[derive(Debug, Clone, Default)]
pub struct Party {
    pub id: i32,
    pub name: String,
    pub coins: Option<i32>,
    pub groups: Vec<TradeGroup>,
    pub tokens: Vec<TokenStack>,
    pub num_items: i32,
    pub num_tokens: i32,
    pub num_credits: i32,
    pub accepts: bool,
    pub can_trade: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Offered<'a> {
    Coins(i32),
    Furni(&'a TradeGroup),
    Token(&'a TokenStack),
}

impl Party {
    fn start(id: i32, name: String, can_trade: bool) -> Self {
        Self { id, name, can_trade, ..Self::default() }
    }

    pub fn has_offer(&self) -> bool {
        self.cells().next().is_some()
    }

    pub fn cells(&self) -> impl Iterator<Item = Offered<'_>> {
        let coins = self.coins.map(Offered::Coins).into_iter();
        coins.chain(self.groups.iter().map(Offered::Furni)).chain(self.tokens.iter().map(Offered::Token))
    }

    pub fn total_items(&self) -> i32 {
        self.num_items + self.num_tokens
    }

    fn set_tokens(&mut self, assets: Vec<NftAsset>) {
        self.num_tokens = assets.len() as i32;
        self.tokens = stack(assets);
        self.accepts = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Countdown {
    elapsed: f32,
    count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfferedKind<'a> {
    pub wall: bool,
    pub type_id: i32,
    pub category: i32,
    pub groupable: bool,
    pub data: &'a StuffData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SilverFee {
    pub required: i32,
    pub paid: TradeSilver,
}

impl SilverFee {
    pub fn total(self) -> i32 {
        self.paid.own + self.paid.other
    }

    pub fn reached(self) -> bool {
        self.total() >= self.required
    }
}

#[derive(Debug, Default)]
pub struct TradingModel {
    state: TradeState,
    pub own: Party,
    pub other: Party,
    pub silver: SilverFee,
    countdown: Option<Countdown>,
    counter: u32,
    pub minimized: bool,
    out: Vec<Output>,
}

impl TradingModel {
    pub fn state(&self) -> TradeState {
        self.state
    }

    pub fn running(&self) -> bool {
        self.state != TradeState::Ready
    }

    pub fn counter(&self) -> u32 {
        self.counter
    }

    pub fn drain(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.out)
    }

    fn send(&mut self, request: Request) {
        self.out.push(Output::Send(request));
    }

    pub fn trades_tokens(&self) -> bool {
        self.silver.required > 0 || !self.own.tokens.is_empty() || !self.other.tokens.is_empty()
    }

    pub fn confirming_tokens(&self) -> bool {
        self.trades_tokens() && self.state == TradeState::Confirmed
    }

    pub fn update_tokens(&mut self, assets: TradeNftAssets) {
        self.own.set_tokens(assets.own);
        self.other.set_tokens(assets.other);
        self.own.accepts = false;
        self.other.accepts = false;
    }

    pub fn change_silver(&mut self, raise: bool) {
        self.send(Request::Silver { raise });
    }

    pub fn inventory_closing(&mut self) -> Result<(), InvalidTransition> {
        if self.confirming_tokens() {
            self.out.push(Output::Notice(MINIMIZED_NOTICE));
            return Ok(());
        }
        self.close()
    }

    pub fn start(&mut self, own: (i32, String, bool), other: (i32, String, bool)) -> Result<(), InvalidTransition> {
        self.own = Party::start(own.0, own.1, own.2);
        self.other = Party::start(other.0, other.1, other.2);
        self.silver = SilverFee::default();
        self.set_state(TradeState::Running)?;
        if !self.own.can_trade && !self.other.can_trade {
            self.out.push(Output::OwnNotification(""));
            self.out.push(Output::OtherNotification(""));
        } else {
            if !self.own.can_trade {
                self.out.push(Output::OwnNotification(OWN_DISABLED));
            }
            if !self.other.can_trade {
                self.out.push(Output::OtherNotification(OTHERS_DISABLED));
            }
        }
        Ok(())
    }

    pub fn close(&mut self) -> Result<(), InvalidTransition> {
        if self.running() {
            if self.state != TradeState::Completed {
                self.request_cancel();
                self.set_state(TradeState::Cancelled)?;
            }
            self.set_state(TradeState::Ready)?;
            self.out.push(Output::SubViewClosed);
        }
        self.minimized = false;
        Ok(())
    }

    pub fn set_state(&mut self, to: TradeState) -> Result<(), InvalidTransition> {
        use TradeState::*;
        let from = self.state;
        if from == to {
            return Ok(());
        }
        let allowed = matches!(
            (from, to),
            (Ready, Running | Completed)
                | (Running, Countdown | Cancelled)
                | (Countdown, Confirming | Cancelled | Running)
                | (Confirming, Confirmed | Completed | Cancelled)
                | (Confirmed, Completed | Cancelled)
                | (Completed, Ready)
                | (Cancelled, Ready | Running)
        );
        if !allowed {
            return Err(InvalidTransition { from, to });
        }
        self.state = to;
        if to == Cancelled || (from == Confirmed && to == Completed) {
            self.minimized = false;
        }
        match (from, to) {
            (Running, Countdown) => self.start_countdown(),
            (Countdown, Running) => self.countdown = None,
            (Confirming | Confirmed, Completed | Cancelled) => self.close()?,
            _ => {}
        }
        Ok(())
    }

    fn start_countdown(&mut self) {
        self.countdown = Some(Countdown { elapsed: 0.0, count: 0 });
        self.counter = COUNTDOWN_TICKS;
    }

    pub fn tick(&mut self, dt: f32) -> Result<bool, InvalidTransition> {
        let Some(mut countdown) = self.countdown else { return Ok(false) };
        countdown.elapsed += dt;
        let mut changed = false;
        while countdown.elapsed >= COUNTDOWN_DELAY && countdown.count < COUNTDOWN_TICKS {
            countdown.elapsed -= COUNTDOWN_DELAY;
            countdown.count += 1;
            self.counter = COUNTDOWN_TICKS - countdown.count;
            changed = true;
        }
        self.countdown = Some(countdown);
        if countdown.count == COUNTDOWN_TICKS {
            self.countdown = None;
            if self.state == TradeState::Countdown {
                self.set_state(TradeState::Confirming)?;
            }
        }
        Ok(changed)
    }

    pub fn update_items(
        &mut self,
        list: TradingItemList,
        coins: Option<i32>,
        populate: impl Fn(&[proto::messages::TradeItem]) -> Vec<TradeGroup>,
    ) {
        let own_first = list.first.user_id == self.own.id;
        (self.own.coins, self.other.coins) = if own_first { (None, coins) } else { (coins, None) };
        let (own, other) = if own_first { (list.first, list.second) } else { (list.second, list.first) };
        self.own.groups = populate(&own.items);
        self.own.num_items = own.num_items;
        self.own.num_credits = own.num_credits;
        self.other.groups = populate(&other.items);
        self.other.num_items = other.num_items;
        self.other.num_credits = other.num_credits;
        self.own.accepts = false;
        self.other.accepts = false;
    }

    pub fn accept(&mut self, user_id: i32, accepts: bool) {
        if user_id == self.own.id {
            self.own.accepts = accepts;
        } else {
            self.other.accepts = accepts;
        }
    }

    pub fn confirmation(&mut self) -> Result<(), InvalidTransition> {
        self.set_state(TradeState::Countdown)
    }

    pub fn completed(&mut self) -> Result<(), InvalidTransition> {
        if self.confirming_tokens() {
            self.out.push(Output::Notice(DONE_NOTICE));
        }
        self.set_state(TradeState::Completed)
    }

    pub fn open_failed(&mut self, failed: TradeOpenFailed) {
        let alert = if failed.already_trading() {
            TradeAlert::AlreadyOpen
        } else {
            TradeAlert::OpenFailed { reason: failed.reason, other_user_name: failed.other_user_name }
        };
        self.out.push(Output::Alert(alert));
    }

    pub fn closed(&mut self, close: TradingClose, commit_error_enabled: bool) -> Result<(), InvalidTransition> {
        if !self.running() {
            return Ok(());
        }
        if close.reason == TradingClose::COMMIT_ERROR {
            if commit_error_enabled {
                self.out.push(Output::Alert(TradeAlert::CommitError));
            }
        } else if close.user_id != self.own.id {
            self.out.push(Output::Alert(TradeAlert::OtherCancelled));
        }
        self.close()
    }

    pub fn other_not_allowed(&mut self) {
        self.out.push(Output::OtherNotification(OTHERS_DISABLED));
    }

    pub fn you_are_not_allowed(&mut self) {
        self.out.push(Output::OwnNotification(OWN_DISABLED));
    }

    pub fn own_item_refs(&self) -> impl Iterator<Item = i32> + '_ {
        self.own.groups.iter().flat_map(|g| g.items.iter().map(|i| i.ref_id))
    }

    pub fn own_assets(&self) -> impl Iterator<Item = i64> + '_ {
        self.own.tokens.iter().flat_map(|stack| stack.assets.iter().copied())
    }

    pub fn can_add_item(&self, kind: &OfferedKind) -> bool {
        if self.own.accepts {
            return false;
        }
        if self.own.groups.len() + usize::from(self.own.coins.is_some()) < MAX_ITEMS_TO_TRADE {
            return true;
        }
        let key = item_group_key(kind.wall, kind.type_id, kind.category, kind.data);
        kind.groupable && self.own.groups.iter().any(|g| g.key == key)
    }

    pub fn add_items(&mut self, ids: &[i32], kind: &OfferedKind) {
        if !kind.groupable
            && let Some(&last) = ids.last()
        {
            self.send(Request::AddItem(last));
            return;
        }
        let accepted: Vec<i32> = ids.iter().copied().filter(|_| self.can_add_item(kind)).collect();
        match accepted.as_slice() {
            [] => {}
            [one] => self.send(Request::AddItem(*one)),
            _ => self.send(Request::AddItems(accepted)),
        }
    }

    pub fn offer(&mut self, ids: &[i32], kind: &OfferedKind) -> bool {
        if self.own_item_refs().count() + ids.len() <= MAX_ITEMS_IN_TRADE {
            self.add_items(ids, kind);
            true
        } else {
            self.out.push(Output::Alert(TradeAlert::TooManyItems));
            false
        }
    }

    pub fn remove_item(&mut self, index: usize) {
        if self.own.accepts {
            return;
        }
        let request = match self.own.cells().nth(index) {
            Some(Offered::Furni(group)) => Some(Request::RemoveItem(group.peek().id)),
            Some(Offered::Token(stack)) => stack.assets.first().map(|asset| Request::RemoveToken(*asset)),
            Some(Offered::Coins(_)) | None => None,
        };
        if let Some(request) = request {
            self.send(request);
        }
    }

    pub fn offer_tokens(&mut self, assets: Vec<i64>) {
        self.send(Request::AddTokens(assets));
    }

    pub fn request_cancel(&mut self) {
        if !self.confirming_tokens() {
            self.send(Request::Close);
        }
    }

    pub fn press_accept(&mut self) -> Result<(), InvalidTransition> {
        match self.state {
            TradeState::Running => {
                if !self.other.has_offer() && !self.own.accepts {
                    self.out.push(Output::Alert(TradeAlert::Scam));
                }
                self.send(if self.own.accepts { Request::Unaccept } else { Request::Accept });
            }
            TradeState::Confirming => {
                self.set_state(TradeState::Confirmed)?;
                self.send(Request::ConfirmAccept);
            }
            _ => {}
        }
        Ok(())
    }

    pub fn press_cancel(&mut self) {
        match self.state {
            TradeState::Running => self.request_cancel(),
            TradeState::Confirming => self.send(Request::ConfirmDecline),
            _ => {}
        }
    }

    pub fn can_accept(&self) -> bool {
        (self.other.has_offer() || self.own.has_offer()) && self.silver.reached()
    }

    pub fn credit_furni_present(&self) -> bool {
        self.own.num_credits > 0 || self.other.num_credits > 0
    }
}

const MINIMIZED_NOTICE: &str = "tradingdialog.minimize_web3";
const DONE_NOTICE: &str = "tradingdialog.done_messsage";
pub const OWN_DISABLED: &str = "${inventory.trading.warning.own_account_disabled}";
pub const OTHERS_DISABLED: &str = "${inventory.trading.warning.others_account_disabled}";

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
