use super::super::users::{Outgoing, empty_message, user_id_message};
use crate::wire::{Reader, WireResult, Writer};

empty_message!(
    GetMarketplaceConfiguration,
    CancelAllMarketplaceOffers,
    GetMarketplaceCanMakeOffer,
    BuyMarketplaceTokens,
    RedeemMarketplaceOfferCredits,
    GetReceivedPrivateMarketplaceOffers,
    GetSentPrivateMarketplaceOffers,
    CancelAllPrivateMarketplaceOffers
);

user_id_message!(
    GetMarketplaceOwnOffers,
    BuyMarketplaceOffer,
    CancelMarketplaceOffer,
    ClearMarketplaceOwnHistory,
    BuyPrivateMarketplaceOffer,
    CancelPrivateMarketplaceOffer
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OfferSource {
    #[default]
    All,
    Collectibles,
    Furni,
}

impl OfferSource {
    pub fn from_index(index: i32) -> Self {
        match index {
            1 => Self::Collectibles,
            2 => Self::Furni,
            _ => Self::All,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Self::All => 0,
            Self::Collectibles => 1,
            Self::Furni => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetMarketplaceOffers {
    pub min_price: i32,
    pub max_price: i32,
    pub query: String,
    pub sort: i32,
    pub combine_uniques: bool,
    pub source: OfferSource,
}

impl GetMarketplaceOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (min_price, max_price, query, sort) = (r.int()?, r.int()?, r.string()?, r.int()?);
        Ok(Self { min_price, max_price, query, sort, combine_uniques: r.bool()?, source: OfferSource::from_index(r.int()?) })
    }
}

impl Outgoing for GetMarketplaceOffers {
    const NAME: &'static str = "GetMarketplaceOffers";
    fn write(&self, w: &mut Writer) {
        w.int(self.min_price).int(self.max_price).str(&self.query).int(self.sort).bool(self.combine_uniques).int(self.source.index());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetMarketplaceItemStats {
    pub category: i32,
    pub type_id: i32,
    pub extra: Option<String>,
}

impl GetMarketplaceItemStats {
    pub const FLOOR: i32 = 1;
    pub const WALL: i32 = 2;
    pub const UNIQUE_LIMITED: i32 = 3;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (category, type_id) = (r.int()?, r.int()?);
        let extra = if r.remaining() > 0 { Some(r.string()?) } else { None };
        Ok(Self { category, type_id, extra })
    }
}

impl Outgoing for GetMarketplaceItemStats {
    const NAME: &'static str = "GetMarketplaceItemStats";
    fn write(&self, w: &mut Writer) {
        w.int(self.category).int(self.type_id);
        if let Some(extra) = self.extra.as_deref().filter(|e| !e.is_empty()) {
            w.str(extra);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetNftMarketplaceItemStats(pub String);

impl Outgoing for GetNftMarketplaceItemStats {
    const NAME: &'static str = "GetNftMarketplaceItemStats";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyNftMarketplaceOffer {
    pub product_code: String,
    pub price: i32,
}

impl Outgoing for BuyNftMarketplaceOffer {
    const NAME: &'static str = "BuyNftMarketplaceOffer";
    fn write(&self, w: &mut Writer) {
        w.str(&self.product_code).int(self.price);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakeOffer {
    pub price: i32,
    pub item_type: i32,
    pub refs: Vec<i32>,
}

impl MakeOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (price, item_type) = (r.int()?, r.int()?);
        let refs = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { price, item_type, refs })
    }

    fn write_body(&self, w: &mut Writer) {
        w.int(self.price).int(self.item_type).int(self.refs.len() as i32);
        for r in &self.refs {
            w.int(*r);
        }
    }
}

impl Outgoing for MakeOffer {
    const NAME: &'static str = "MakeOffer";
    fn write(&self, w: &mut Writer) {
        self.write_body(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakePrivateOffer {
    pub offer: MakeOffer,
    pub friend_id: i32,
}

impl MakePrivateOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { offer: MakeOffer::parse(r)?, friend_id: r.int()? })
    }
}

impl Outgoing for MakePrivateOffer {
    const NAME: &'static str = "MakePrivateOffer";
    fn write(&self, w: &mut Writer) {
        self.offer.write_body(w);
        w.int(self.friend_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakeNftMarketplaceOffer {
    pub item_type: i32,
    pub ref_id: i32,
    pub price: i32,
}

impl Outgoing for MakeNftMarketplaceOffer {
    const NAME: &'static str = "MakeNftMarketplaceOffer";
    fn write(&self, w: &mut Writer) {
        w.int(self.item_type).int(self.ref_id).int(self.price);
    }
}
