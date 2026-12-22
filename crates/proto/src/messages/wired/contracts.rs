use super::trade::TradeRulesDefinition;
use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

pub const CONTRACT_PAYMENT_ANY: i16 = 0;
pub const CONTRACT_PAYMENT_REQUIREMENTS: i16 = 1;

const PAYMENT: i16 = 0;
const TRADE: i16 = 1;
const REWARD: i16 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractTerms {
    Payment { mode: i16, receive_text: String, layout_type: String },
    Trade,
    Reward { category: i16, show_dialog: bool, text: String },
    Unknown(i16),
}

impl ContractTerms {
    fn kind(&self) -> i16 {
        match self {
            Self::Payment { .. } => PAYMENT,
            Self::Trade => TRADE,
            Self::Reward { .. } => REWARD,
            Self::Unknown(kind) => *kind,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredContract {
    pub id: i32,
    pub definition: TradeRulesDefinition,
    pub terms: ContractTerms,
}

impl WiredContract {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let id = r.int()?;
        let kind = r.short()?;
        let definition = TradeRulesDefinition::parse(r)?;
        let terms = match kind {
            PAYMENT => ContractTerms::Payment { mode: r.short()?, receive_text: r.string()?, layout_type: r.string()? },
            TRADE => ContractTerms::Trade,
            REWARD => ContractTerms::Reward { category: r.short()?, show_dialog: r.bool()?, text: r.string()? },
            other => ContractTerms::Unknown(other),
        };
        Ok(Self { id, definition, terms })
    }
}

impl Outgoing for WiredContract {
    const NAME: &'static str = "WiredUpdateContract";

    fn write(&self, w: &mut Writer) {
        w.int(self.id).short(self.terms.kind());
        self.definition.write(w);
        match &self.terms {
            ContractTerms::Payment { mode, receive_text, layout_type } => {
                w.short(*mode).str(receive_text).str(layout_type);
            }
            ContractTerms::Reward { category, show_dialog, text } => {
                w.short(*category).bool(*show_dialog).str(text);
            }
            ContractTerms::Trade | ContractTerms::Unknown(_) => {}
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredContractUpdateResult {
    pub id: i32,
    pub success: bool,
    pub fail_code: String,
}

impl WiredContractUpdateResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, success: r.bool()?, fail_code: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).bool(self.success).str(&self.fail_code);
    }
}

#[cfg(test)]
mod tests {
    use super::super::transactions::{
        ChestItemType, TRADE_REQUIREMENT_COIN, TRADE_REQUIREMENT_FURNI, TradeRequirementNode, TradeRequirementRule,
    };
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn rule() -> TradeRequirementRule {
        let item = ChestItemType { is_wall_item: true, type_id: 7, legacy_poster_id: "12".into() };
        TradeRequirementRule {
            nodes: vec![
                TradeRequirementNode { kind: TRADE_REQUIREMENT_COIN, amount: 5, item_type: None },
                TradeRequirementNode { kind: TRADE_REQUIREMENT_FURNI, amount: 2, item_type: Some(item) },
            ],
        }
    }

    #[test]
    fn every_contract_reads_back_what_it_writes() {
        let payment =
            ContractTerms::Payment { mode: CONTRACT_PAYMENT_REQUIREMENTS, receive_text: "a pass".into(), layout_type: "games".into() };
        let reward = ContractTerms::Reward { category: 13, show_dialog: true, text: "well\ndone".into() };
        for (terms, you_give, you_get) in [
            (payment, Some(vec![rule(), rule()]), None),
            (ContractTerms::Trade, Some(vec![rule()]), Some(rule())),
            (reward, None, Some(rule())),
        ] {
            let contract = WiredContract { id: 31, definition: TradeRulesDefinition { you_give, you_get }, terms };
            let bytes = body(|w| contract.write(w));
            let mut r = Reader::new(&bytes);
            assert_eq!(WiredContract::parse(&mut r).unwrap(), contract);
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn unknown_contracts_keep_their_kind() {
        let bytes = body(|w| {
            w.int(3).short(9).bool(false).bool(false);
        });
        assert_eq!(WiredContract::parse(&mut Reader::new(&bytes)).unwrap().terms, ContractTerms::Unknown(9));
    }

    #[test]
    fn update_results_round_trip() {
        let result = WiredContractUpdateResult { id: 4, success: false, fail_code: "too_many".into() };
        let bytes = body(|w| result.write(w));
        assert_eq!(WiredContractUpdateResult::parse(&mut Reader::new(&bytes)).unwrap(), result);
    }
}
