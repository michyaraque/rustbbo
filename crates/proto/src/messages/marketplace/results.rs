use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketplaceBuyOfferResult {
    pub result: i32,
    pub offer_id: i32,
    pub new_price: i32,
    pub requested_offer_id: i32,
}

impl MarketplaceBuyOfferResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result: r.int()?, offer_id: r.int()?, new_price: r.int()?, requested_offer_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.result).int(self.offer_id).int(self.new_price).int(self.requested_offer_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketplaceCanMakeOfferResult {
    pub result: i32,
    pub token_count: i32,
}

impl MarketplaceCanMakeOfferResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result: r.int()?, token_count: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.result).int(self.token_count);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CancelledOffers {
    pub offer_ids: Vec<i32>,
    pub success: bool,
}

impl CancelledOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let offer_ids = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { offer_ids, success: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.offer_ids.len() as i32);
        for id in &self.offer_ids {
            w.int(*id);
        }
        w.bool(self.success);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketplaceCancelOfferResult {
    pub offer_id: i32,
    pub success: bool,
}

impl MarketplaceCancelOfferResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { offer_id: r.int()?, success: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).bool(self.success);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NftMarketplaceBuyOfferResult {
    pub result: String,
    pub offer_id: i64,
    pub price: i32,
}

impl NftMarketplaceBuyOfferResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result: r.string()?, offer_id: r.long()?, price: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateMarketplaceBuyOfferResult {
    pub result: i32,
    pub offer_id: i32,
}

impl PrivateMarketplaceBuyOfferResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result: r.int()?, offer_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.result).int(self.offer_id);
    }
}
