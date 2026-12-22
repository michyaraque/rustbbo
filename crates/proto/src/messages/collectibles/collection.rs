use super::{CollectibleItem, Wallet, list, write_list};
use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const CLAIMABLE: i16 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetNftCollections(pub Wallet);

impl Outgoing for GetNftCollections {
    const NAME: &'static str = "GetNftCollections";
    fn write(&self, w: &mut Writer) {
        w.str(self.0.address());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCollectorScore(pub Wallet);

impl Outgoing for GetCollectorScore {
    const NAME: &'static str = "GetCollectorScore";
    fn write(&self, w: &mut Writer) {
        w.str(self.0.address());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimCollectionBonus {
    pub collection_id: String,
    pub wallet: Wallet,
}

impl Outgoing for ClaimCollectionBonus {
    const NAME: &'static str = "NftCollectiblesClaimBonusItem";
    fn write(&self, w: &mut Writer) {
        w.str(&self.collection_id).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimCollectionReward {
    pub collection_id: String,
    pub wallet: Wallet,
}

impl Outgoing for ClaimCollectionReward {
    const NAME: &'static str = "NftCollectiblesClaimRewardItem";
    fn write(&self, w: &mut Writer) {
        w.str(&self.collection_id).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemClaim {
    pub claim_id: String,
    pub claimed: i32,
    pub limit: i32,
    pub status: i16,
}

impl ItemClaim {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { claim_id: r.string()?, claimed: r.int()?, limit: r.int()?, status: r.short()? })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.claim_id).int(self.claimed).int(self.limit).short(self.status);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prize {
    pub item: CollectibleItem,
    pub claim: ItemClaim,
    pub claiming: bool,
}

impl Prize {
    pub fn claimed(&self) -> bool {
        (self.claim.claimed > 0 && self.claim.claimed >= self.claim.limit) || self.claiming
    }

    pub fn claimable(&self) -> bool {
        self.claim.status == CLAIMABLE && !self.claimed() && self.claim.claimed < self.claim.limit
    }

    pub fn finish(&mut self, success: bool) {
        self.claiming = false;
        if success {
            self.claim.claimed += 1;
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NftCollection {
    pub items: Vec<CollectibleItem>,
    pub id: String,
    pub name: String,
    pub score: i32,
    pub total_score: i32,
    pub boost_score: i32,
    pub bonus: Option<Prize>,
    pub reward: Option<Prize>,
    pub released_ms: i64,
    pub snapshot_ms: i64,
    pub status: i16,
}

impl NftCollection {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let items = list(r, CollectibleItem::parse_owned)?;
        let (id, name) = (r.string()?, r.string()?);
        let (score, total_score, boost_score) = (r.int()?, r.int()?, r.int()?);
        let bonus = r.bool()?.then(|| CollectibleItem::parse_owned(r)).transpose()?;
        let reward = r.bool()?.then(|| CollectibleItem::parse_owned(r)).transpose()?;
        let (released_ms, snapshot_ms, status) = (r.long()?, r.long()?, r.short()?);
        let mut prize =
            |item: Option<CollectibleItem>| item.map(|item| Ok(Prize { item, claim: ItemClaim::parse(r)?, claiming: false })).transpose();
        let (bonus, reward) = (prize(bonus)?, prize(reward)?);
        Ok(Self { items, id, name, score, total_score, boost_score, bonus, reward, released_ms, snapshot_ms, status })
    }

    pub fn write(&self, w: &mut Writer) {
        write_list(w, &self.items, CollectibleItem::write_owned);
        w.str(&self.id).str(&self.name).int(self.score).int(self.total_score).int(self.boost_score);
        for prize in [&self.bonus, &self.reward] {
            w.bool(prize.is_some());
            if let Some(prize) = prize {
                prize.item.write_owned(w);
            }
        }
        w.long(self.released_ms).long(self.snapshot_ms).short(self.status);
        for prize in [&self.bonus, &self.reward].into_iter().flatten() {
            prize.claim.write(w);
        }
    }

    pub fn collected(&self) -> usize {
        self.items.iter().filter(|item| item.amount > 0).count()
    }

    pub fn progress(&self) -> f64 {
        self.collected() as f64 * 100.0 / self.items.len() as f64
    }

    pub fn bonus_claimable(&self) -> bool {
        self.bonus.as_ref().is_some_and(Prize::claimable)
    }

    pub fn reward_claimable(&self) -> bool {
        self.reward.as_ref().is_some_and(Prize::claimable)
    }

    pub fn snapshot_passed(&self, now_ms: i64) -> bool {
        self.snapshot_ms < now_ms
    }
}

pub fn parse_nft_collections(r: &mut Reader) -> WireResult<Vec<NftCollection>> {
    list(r, NftCollection::parse)
}

pub fn write_nft_collections(w: &mut Writer, collections: &[NftCollection]) {
    write_list(w, collections, NftCollection::write);
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CollectorScore {
    pub score: i32,
    pub highest: i32,
    pub level: i32,
}

impl CollectorScore {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { score: r.int()?, highest: r.int()?, level: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.score).int(self.highest).int(self.level);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionClaimResult {
    pub collection_id: String,
    pub wallet: Wallet,
    pub success: bool,
}

impl CollectionClaimResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { collection_id: r.string()?, wallet: Wallet::parse(r)?, success: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.collection_id).str(self.wallet.address()).bool(self.success);
    }
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    fn item(amount: i32) -> CollectibleItem {
        CollectibleItem { product_type: 1, item_type_id: "12".into(), amount, ..CollectibleItem::default() }
    }

    fn prize(claimed: i32, status: i16) -> Prize {
        Prize { item: item(0), claim: ItemClaim { claim_id: "c".into(), claimed, limit: 1, status }, claiming: false }
    }

    #[test]
    fn collections_round_trip_with_the_claims_after_the_dates() {
        let both = NftCollection {
            items: vec![item(2), item(0), item(1)],
            id: "set_a".into(),
            name: "Set A".into(),
            score: 10,
            total_score: 30,
            boost_score: 15,
            bonus: Some(prize(0, 0)),
            reward: Some(prize(1, 0)),
            released_ms: 1_000,
            snapshot_ms: 2_000,
            status: 1,
        };
        let reward_only = NftCollection { bonus: None, ..both.clone() };
        let bytes = body(|w| write_nft_collections(w, &[both.clone(), reward_only.clone()]));
        assert_eq!(parse_nft_collections(&mut Reader::new(&bytes)).unwrap(), vec![both.clone(), reward_only]);
        assert_eq!(both.collected(), 2);
        assert!(both.bonus_claimable() && !both.reward_claimable());
        assert!(both.snapshot_passed(2_001) && !both.snapshot_passed(2_000));
    }

    #[test]
    fn a_prize_being_claimed_counts_as_claimed_until_it_fails() {
        let mut prize = prize(0, 0);
        assert!(prize.claimable());
        prize.claiming = true;
        assert!(prize.claimed() && !prize.claimable());
        prize.finish(false);
        assert!(prize.claimable());
        prize.finish(true);
        assert!(prize.claimed() && !prize.claimable());
        assert!(!Prize { claim: ItemClaim { limit: 1, status: 1, ..ItemClaim::default() }, ..Prize::default() }.claimable());
    }
}
