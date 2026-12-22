use super::{CollectibleItem, Wallet, list, write_list};
use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetNftClaims(pub Wallet);

impl Outgoing for GetNftClaims {
    const NAME: &'static str = "GetNftClaims";
    fn write(&self, w: &mut Writer) {
        w.str(self.0.address());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClaimNftClaims {
    pub claim_id: String,
    pub wallet: Wallet,
}

impl Outgoing for ClaimNftClaims {
    const NAME: &'static str = "ClaimNftClaims";
    fn write(&self, w: &mut Writer) {
        w.str(&self.claim_id).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NftClaim {
    pub claim_id: String,
    pub status: i32,
    pub claimed: i32,
    pub limit: i32,
    pub valid_from_ms: i64,
    pub valid_to_ms: i64,
    pub created_ms: i64,
    pub updated_ms: i64,
    pub collection: String,
    pub product_code: String,
    pub wallet: Wallet,
    pub item: CollectibleItem,
    pub set_id: String,
    pub set_name: String,
}

impl NftClaim {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            claim_id: r.string()?,
            status: r.int()?,
            claimed: r.int()?,
            limit: r.int()?,
            valid_from_ms: r.long()?,
            valid_to_ms: r.long()?,
            created_ms: r.long()?,
            updated_ms: r.long()?,
            collection: r.string()?,
            product_code: r.string()?,
            wallet: Wallet::parse(r)?,
            item: CollectibleItem::parse(r)?,
            set_id: r.string()?,
            set_name: r.string()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.claim_id).int(self.status).int(self.claimed).int(self.limit);
        w.long(self.valid_from_ms).long(self.valid_to_ms).long(self.created_ms).long(self.updated_ms);
        w.str(&self.collection).str(&self.product_code).str(self.wallet.address());
        self.item.write(w);
        w.str(&self.set_id).str(&self.set_name);
    }
}

pub fn parse_nft_claims(r: &mut Reader) -> WireResult<Vec<NftClaim>> {
    list(r, NftClaim::parse)
}

pub fn write_nft_claims(w: &mut Writer, claims: &[NftClaim]) {
    write_list(w, claims, NftClaim::write);
}

pub fn parse_nft_claim_result(r: &mut Reader) -> WireResult<i16> {
    r.short()
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn claims_round_trip_with_the_set_after_the_item() {
        let claim = NftClaim {
            claim_id: "claim_1".into(),
            claimed: 1,
            limit: 3,
            valid_to_ms: 1_900_000_000_000,
            wallet: Wallet::new("0xdemo"),
            item: CollectibleItem { item_type_id: "9".into(), ..CollectibleItem::default() },
            set_id: "set_a".into(),
            set_name: "Set A".into(),
            ..NftClaim::default()
        };
        let bytes = body(|w| write_nft_claims(w, std::slice::from_ref(&claim)));
        assert_eq!(parse_nft_claims(&mut Reader::new(&bytes)).unwrap(), vec![claim]);
    }
}
