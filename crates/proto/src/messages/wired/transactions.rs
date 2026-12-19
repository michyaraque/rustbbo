use super::{list, write_ints};
use crate::wire::{Reader, WireResult, Writer};

pub const LOG_LIST_TYPE_CHEST: i32 = 0;
pub const LOG_LIST_TYPE_ROOM: i32 = 1;

pub const TRANSACTION_SUCCESS_REWARD: i32 = 2;

pub const TRADE_REQUIREMENT_COIN: i8 = 0;
pub const TRADE_REQUIREMENT_FURNI: i8 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionInfo {
    pub transaction_id: i64,
    pub flat_id: i32,
    pub transaction_type: i32,
    pub definition_info: String,
    pub user_id: i32,
    pub user_name: String,
    pub timestamp: i64,
    pub readable_timestamp: String,
    pub chest_count: i32,
    pub withdraw_furni_count: i32,
    pub deposit_furni_count: i32,
    pub withdraw_coins_count: i32,
    pub deposit_coins_count: i32,
}

impl WiredTransactionInfo {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            transaction_id: r.long()?,
            flat_id: r.int()?,
            transaction_type: r.int()?,
            definition_info: r.string()?,
            user_id: r.int()?,
            user_name: r.string()?,
            timestamp: r.long()?,
            readable_timestamp: r.string()?,
            chest_count: r.int()?,
            withdraw_furni_count: r.int()?,
            deposit_furni_count: r.int()?,
            withdraw_coins_count: r.int()?,
            deposit_coins_count: r.int()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.long(self.transaction_id).int(self.flat_id).int(self.transaction_type).str(&self.definition_info);
        w.int(self.user_id).str(&self.user_name).long(self.timestamp).str(&self.readable_timestamp);
        w.int(self.chest_count).int(self.withdraw_furni_count).int(self.deposit_furni_count);
        w.int(self.withdraw_coins_count).int(self.deposit_coins_count);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionLogList {
    pub list_type: i32,
    pub list_id: i64,
    pub total_logs: i32,
    pub current_page: i32,
    pub amount: i32,
    pub logs: Vec<WiredTransactionInfo>,
}

impl WiredTransactionLogList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            list_type: r.int()?,
            list_id: r.long()?,
            total_logs: r.int()?,
            current_page: r.int()?,
            amount: r.int()?,
            logs: list(r, WiredTransactionInfo::parse)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.list_type).long(self.list_id).int(self.total_logs).int(self.current_page).int(self.amount);
        w.int(self.logs.len() as i32);
        for log in &self.logs {
            log.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ChestItemType {
    pub is_wall_item: bool,
    pub type_id: i32,
    pub legacy_poster_id: String,
}

impl ChestItemType {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { is_wall_item: r.bool()?, type_id: r.int()?, legacy_poster_id: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.is_wall_item).int(self.type_id).str(&self.legacy_poster_id);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionDetails {
    pub transaction_info: WiredTransactionInfo,
    pub chest_ids: Vec<i32>,
    pub deposited_furnis: Vec<(ChestItemType, i32)>,
    pub withdrawn_furnis: Vec<(ChestItemType, i32)>,
    pub is_incomplete_data: bool,
}

impl WiredTransactionDetails {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let transaction_info = WiredTransactionInfo::parse(r)?;
        let chest_ids = list(r, |r| r.int())?;
        let furnis = |r: &mut Reader| Ok((ChestItemType::parse(r)?, r.int()?));
        let deposited_furnis = list(r, furnis)?;
        let withdrawn_furnis = list(r, furnis)?;
        let is_incomplete_data = r.bool()?;
        Ok(Self { transaction_info, chest_ids, deposited_furnis, withdrawn_furnis, is_incomplete_data })
    }

    pub fn write(&self, w: &mut Writer) {
        self.transaction_info.write(w);
        write_ints(w, &self.chest_ids);
        for furnis in [&self.deposited_furnis, &self.withdrawn_furnis] {
            w.int(furnis.len() as i32);
            for (item, count) in furnis {
                item.write(w);
                w.int(*count);
            }
        }
        w.bool(self.is_incomplete_data);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionFail {
    pub failure_type: i32,
}

impl WiredTransactionFail {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { failure_type: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.failure_type);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeRequirementNode {
    pub kind: i8,
    pub amount: i32,
    pub item_type: Option<ChestItemType>,
}

impl TradeRequirementNode {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.byte()?;
        let amount = r.int()?;
        let item_type = if kind == TRADE_REQUIREMENT_FURNI { Some(ChestItemType::parse(r)?) } else { None };
        Ok(Self { kind, amount, item_type })
    }

    pub fn write(&self, w: &mut Writer) {
        w.byte(self.kind).int(self.amount);
        if self.kind == TRADE_REQUIREMENT_FURNI && let Some(item) = &self.item_type {
            item.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeRequirementRule {
    pub nodes: Vec<TradeRequirementNode>,
}

impl TradeRequirementRule {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { nodes: list(r, TradeRequirementNode::parse)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.nodes.len() as i32);
        for node in &self.nodes {
            node.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionSuccess {
    pub success_type: i32,
    pub reward_contents: Option<TradeRequirementRule>,
    pub reward_text: Option<String>,
    pub open_by_default: bool,
}

impl WiredTransactionSuccess {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let success_type = r.int()?;
        let mut reward_contents = None;
        let mut reward_text = None;
        let mut open_by_default = false;
        if success_type == TRANSACTION_SUCCESS_REWARD && r.remaining() > 0 {
            reward_contents = Some(TradeRequirementRule::parse(r)?);
            reward_text = Some(r.string()?);
            open_by_default = r.bool()?;
        }
        Ok(Self { success_type, reward_contents, reward_text, open_by_default })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.success_type);
        if self.success_type == TRANSACTION_SUCCESS_REWARD && let Some(contents) = &self.reward_contents {
            contents.write(w);
            w.str(self.reward_text.as_deref().unwrap_or_default()).bool(self.open_by_default);
        }
    }
}
