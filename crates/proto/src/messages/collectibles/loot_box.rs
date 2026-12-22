use super::CollectibleItem;
use crate::messages::Outgoing;
use crate::messages::users::user_id_message;
use crate::wire::{Reader, WireResult, Writer};

const START: i16 = 0;
const FINISH: i16 = 1;

user_id_message!(RedeemNftLootBox);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootBoxResult {
    Success,
    Fail,
    NotInCollectorWallet,
    Other(i16),
}

impl LootBoxResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.short()? {
            0 => Self::Success,
            1 => Self::Fail,
            2 => Self::NotInCollectorWallet,
            other => Self::Other(other),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LootBoxState {
    pub started: bool,
    pub opener_id: i32,
    pub reward: CollectibleItem,
}

impl LootBoxState {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { started: r.short()? == START, opener_id: r.int()?, reward: CollectibleItem::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.short(if self.started { START } else { FINISH }).int(self.opener_id);
        self.reward.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn a_loot_box_state_round_trips() {
        let state = LootBoxState { started: false, opener_id: 12, reward: CollectibleItem { rarity: "epic".into(), ..Default::default() } };
        let bytes = body(|w| state.write(w));
        assert_eq!(LootBoxState::parse(&mut Reader::new(&bytes)).unwrap(), state);
    }

    #[test]
    fn loot_box_results_tell_the_wrong_wallet_apart() {
        let results = [0, 1, 2, 9].map(|code| {
            let bytes = body(|w| {
                w.short(code);
            });
            LootBoxResult::parse(&mut Reader::new(&bytes)).unwrap()
        });
        assert_eq!(results, [LootBoxResult::Success, LootBoxResult::Fail, LootBoxResult::NotInCollectorWallet, LootBoxResult::Other(9)]);
    }
}
