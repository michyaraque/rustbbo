use super::StuffData;
use super::users::{Outgoing, empty_message, user_id_message};
use crate::wire::{Reader, WireError, WireResult, Writer};

pub const OFFER_FLOOR: i32 = 1;
pub const OFFER_WALL: i32 = 2;
const OFFER_UNIQUE: i32 = 3;
const OFFER_USABLE: i32 = 4;
const OFFER_NFT: i32 = 5;
const MAX_LIST_LENGTH: usize = 500;
const UNIQUE_FLAG: i32 = 256;
const STATUS_SOLD: i32 = 2;
const STATUS_EXPIRED: i32 = 3;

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

#[derive(Debug, Clone, PartialEq)]
pub enum OfferItem {
    Floor { data: StuffData, used: Option<bool> },
    Wall { extra: String },
    Unique { serial: i32, series: i32 },
    Nft { product_code: String, kind: i32 },
    Other(i32),
}

impl OfferItem {
    pub fn furni_type(&self) -> i32 {
        match self {
            Self::Floor { .. } | Self::Unique { .. } => OFFER_FLOOR,
            Self::Wall { .. } => OFFER_WALL,
            Self::Nft { kind, .. } => *kind,
            Self::Other(kind) => *kind,
        }
    }

    pub fn is_nft(&self) -> bool {
        matches!(self, Self::Nft { .. })
    }

    pub fn extra(&self) -> &str {
        match self {
            Self::Wall { extra } => extra,
            _ => "",
        }
    }

    pub fn serial(&self) -> Option<(i32, i32)> {
        match self {
            Self::Unique { serial, series } => Some((*serial, *series)),
            Self::Floor { data, .. } => data.unique_serial,
            _ => None,
        }
    }

    pub fn rarity_level(&self) -> Option<i32> {
        match self {
            Self::Floor { data, .. } => data.rarity_level(),
            _ => None,
        }
    }

    pub fn usage(&self) -> Option<bool> {
        match self {
            Self::Floor { used, .. } => *used,
            _ => None,
        }
    }

    pub fn product_code(&self) -> Option<&str> {
        match self {
            Self::Nft { product_code, .. } => Some(product_code),
            _ => None,
        }
    }

    fn wire_type(&self) -> i32 {
        match self {
            Self::Floor { used: Some(_), .. } => OFFER_USABLE,
            Self::Floor { .. } => OFFER_FLOOR,
            Self::Wall { .. } => OFFER_WALL,
            Self::Unique { .. } => OFFER_UNIQUE,
            Self::Nft { .. } => OFFER_NFT,
            Self::Other(kind) => *kind,
        }
    }

    fn parse_public(r: &mut Reader, keep_usage: bool) -> WireResult<(i32, Self)> {
        let kind = r.int()?;
        Ok(match kind {
            OFFER_FLOOR | OFFER_USABLE => {
                let furni = r.int()?;
                let data = StuffData::parse(r)?;
                let used = if kind == OFFER_USABLE { Some(r.bool()?) } else { None };
                (furni, Self::Floor { data, used: used.filter(|_| keep_usage) })
            }
            OFFER_WALL => (r.int()?, Self::Wall { extra: r.string()? }),
            OFFER_UNIQUE => (r.int()?, Self::Unique { serial: r.int()?, series: r.int()? }),
            OFFER_NFT => {
                let product_code = r.string()?;
                (r.int()?, Self::Nft { product_code, kind: r.int()? })
            }
            other => (0, Self::Other(other)),
        })
    }

    fn write_public(&self, w: &mut Writer, furni_id: i32) {
        w.int(self.wire_type());
        match self {
            Self::Floor { data, used } => {
                w.int(furni_id);
                write_legacy(w, data);
                if let Some(used) = used {
                    w.bool(*used);
                }
            }
            Self::Wall { extra } => {
                w.int(furni_id).str(extra);
            }
            Self::Unique { serial, series } => {
                w.int(furni_id).int(*serial).int(*series);
            }
            Self::Nft { product_code, kind } => {
                w.str(product_code).int(furni_id).int(*kind);
            }
            Self::Other(_) => {}
        }
    }
}

fn write_legacy(w: &mut Writer, data: &StuffData) {
    match data.unique_serial {
        Some((serial, series)) => {
            w.int(UNIQUE_FLAG).str(&data.state).int(serial).int(series);
        }
        None => {
            w.int(0).str(&data.state);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketplaceOffer {
    pub offer_id: i32,
    pub status: i32,
    pub furni_id: i32,
    pub item: OfferItem,
    pub price: i32,
    pub time_left_minutes: i32,
    pub average_price: i32,
    pub offer_count: i32,
}

impl MarketplaceOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (offer_id, status) = (r.int()?, r.int()?);
        let (furni_id, item) = OfferItem::parse_public(r, true)?;
        let (price, time_left_minutes, average_price, offer_count) = (r.int()?, r.int()?, r.int()?, r.int()?);
        Ok(Self { offer_id, status, furni_id, item, price, time_left_minutes, average_price, offer_count })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).int(self.status);
        self.item.write_public(w, self.furni_id);
        w.int(self.price).int(self.time_left_minutes).int(self.average_price).int(self.offer_count);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketplaceOffers {
    pub offers: Vec<MarketplaceOffer>,
    pub total: i32,
}

impl MarketplaceOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut offers = Vec::new();
        for i in 0..r.int()?.max(0) as usize {
            let offer = MarketplaceOffer::parse(r)?;
            if i < MAX_LIST_LENGTH {
                offers.push(offer);
            }
        }
        Ok(Self { offers, total: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.offers.len() as i32);
        for offer in &self.offers {
            offer.write(w);
        }
        w.int(self.total);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnOffer {
    pub offer_id: i32,
    pub status: i32,
    pub furni_id: i32,
    pub item: OfferItem,
    pub price: i32,
    pub time_left_minutes: i32,
    pub average_price: i32,
    pub status_time: Option<i64>,
}

impl OwnOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (offer_id, status) = (r.int()?, r.int()?);
        let (furni_id, item) = OfferItem::parse_public(r, false)?;
        let (price, time_left_minutes, average_price) = (r.int()?, r.int()?, r.int()?);
        let status_time = if status == STATUS_SOLD || status == STATUS_EXPIRED { Some(r.long()?) } else { None };
        Ok(Self { offer_id, status, furni_id, item, price, time_left_minutes, average_price, status_time })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).int(self.status);
        self.item.write_public(w, self.furni_id);
        w.int(self.price).int(self.time_left_minutes).int(self.average_price);
        if self.status == STATUS_SOLD || self.status == STATUS_EXPIRED {
            w.long(self.status_time.unwrap_or(0));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketplaceOwnOffers {
    pub credits_waiting: i32,
    pub offers: Vec<OwnOffer>,
}

impl MarketplaceOwnOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let credits_waiting = r.int()?;
        let mut offers = Vec::new();
        for i in 0..r.int()?.max(0) as usize {
            let offer = OwnOffer::parse(r)?;
            if i < MAX_LIST_LENGTH {
                offers.push(offer);
            }
        }
        Ok(Self { credits_waiting, offers })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.credits_waiting).int(self.offers.len() as i32);
        for offer in &self.offers {
            offer.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrivateOffer {
    pub target_id: i32,
    pub owner_id: i32,
    pub offer_id: i32,
    pub status: i32,
    pub furni_id: i32,
    pub item: OfferItem,
    pub price: i32,
    pub time_left_minutes: i32,
    pub average_price: i32,
}

impl PrivateOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (target_id, owner_id, offer_id, status) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let (kind, furni_id) = (r.int()?, r.int()?);
        let item = match kind {
            OFFER_FLOOR | OFFER_USABLE => {
                let data = StuffData::parse(r)?;
                let used = if kind == OFFER_USABLE { Some(r.bool()?) } else { None };
                OfferItem::Floor { data, used }
            }
            OFFER_WALL => OfferItem::Wall { extra: r.string()? },
            OFFER_UNIQUE => OfferItem::Unique { serial: r.int()?, series: r.int()? },
            other => return Err(WireError::Unsupported(other)),
        };
        let (price, time_left_minutes, average_price) = (r.int()?, r.int()?, r.int()?);
        Ok(Self { target_id, owner_id, offer_id, status, furni_id, item, price, time_left_minutes, average_price })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.target_id).int(self.owner_id).int(self.offer_id).int(self.status).int(self.item.wire_type()).int(self.furni_id);
        match &self.item {
            OfferItem::Floor { data, used } => {
                write_legacy(w, data);
                if let Some(used) = used {
                    w.bool(*used);
                }
            }
            OfferItem::Wall { extra } => {
                w.str(extra);
            }
            OfferItem::Unique { serial, series } => {
                w.int(*serial).int(*series);
            }
            OfferItem::Nft { .. } | OfferItem::Other(_) => {}
        }
        w.int(self.price).int(self.time_left_minutes).int(self.average_price);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrivateMarketplaceOffers(pub Vec<PrivateOffer>);

impl PrivateMarketplaceOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self((0..r.int()?.max(0)).map(|_| PrivateOffer::parse(r)).collect::<WireResult<_>>()?))
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for offer in &self.0 {
            offer.write(w);
        }
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MarketplaceConfiguration {
    pub enabled: bool,
    pub commission: i32,
    pub token_batch_price: i32,
    pub token_batch_size: i32,
    pub offer_min_price: i32,
    pub offer_max_price: i32,
    pub expiration_hours: i32,
    pub average_price_period: i32,
    pub selling_fee_percentage: i32,
    pub revenue_limit: i32,
    pub half_tax_limit: i32,
    pub nft: Option<NftMarketplaceConfiguration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NftMarketplaceConfiguration {
    pub enabled: bool,
    pub offer_min_price: i32,
    pub offer_max_price: i32,
    pub expiration_minutes: i32,
    pub average_price_period: i32,
    pub selling_fee_percentage: i32,
    pub half_tax_limit: i32,
}

impl MarketplaceConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (enabled, commission, token_batch_price, token_batch_size) = (r.bool()?, r.int()?, r.int()?, r.int()?);
        let (offer_min_price, offer_max_price, expiration_hours, average_price_period) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let (selling_fee_percentage, revenue_limit, half_tax_limit) = (r.int()?, r.int()?, r.int()?);
        let nft = if r.remaining() > 0 {
            Some(NftMarketplaceConfiguration {
                enabled: r.bool()?,
                offer_min_price: r.int()?,
                offer_max_price: r.int()?,
                expiration_minutes: r.int()?,
                average_price_period: r.int()?,
                selling_fee_percentage: r.int()?,
                half_tax_limit: r.int()?,
            })
        } else {
            None
        };
        Ok(Self {
            enabled,
            commission,
            token_batch_price,
            token_batch_size,
            offer_min_price,
            offer_max_price,
            expiration_hours,
            average_price_period,
            selling_fee_percentage,
            revenue_limit,
            half_tax_limit,
            nft,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.enabled).int(self.commission).int(self.token_batch_price).int(self.token_batch_size);
        w.int(self.offer_min_price).int(self.offer_max_price).int(self.expiration_hours).int(self.average_price_period);
        w.int(self.selling_fee_percentage).int(self.revenue_limit).int(self.half_tax_limit);
        if let Some(n) = &self.nft {
            w.bool(n.enabled).int(n.offer_min_price).int(n.offer_max_price).int(n.expiration_minutes);
            w.int(n.average_price_period).int(n.selling_fee_percentage).int(n.half_tax_limit);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketplaceItemStats {
    pub average_price: i32,
    pub offer_count: i32,
    pub history_length: i32,
    pub history: Vec<(i32, i32, i32)>,
    pub furni: Option<(i32, i32)>,
    pub lowest_current_price: i32,
    pub suggested_price: i32,
}

impl MarketplaceItemStats {
    fn parse_with(r: &mut Reader, furni: bool) -> WireResult<Self> {
        let (average_price, offer_count, history_length) = (r.int()?, r.int()?, r.int()?);
        let history = (0..r.int()?.max(0)).map(|_| Ok((r.int()?, r.int()?, r.int()?))).collect::<WireResult<_>>()?;
        let furni = if furni { Some((r.int()?, r.int()?)) } else { None };
        Ok(Self { average_price, offer_count, history_length, history, furni, lowest_current_price: r.int()?, suggested_price: r.int()? })
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Self::parse_with(r, true)
    }

    pub fn parse_nft(r: &mut Reader) -> WireResult<Self> {
        Self::parse_with(r, false)
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.average_price).int(self.offer_count).int(self.history_length).int(self.history.len() as i32);
        for &(day, average, sold) in &self.history {
            w.int(day).int(average).int(sold);
        }
        if let Some((category, type_id)) = self.furni {
            w.int(category).int(type_id);
        }
        w.int(self.lowest_current_price).int(self.suggested_price);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn legacy(state: &str, serial: Option<(i32, i32)>) -> StuffData {
        StuffData { state: state.into(), unique_serial: serial, ..StuffData::default() }
    }

    fn public(offer_id: i32, item: OfferItem) -> MarketplaceOffer {
        MarketplaceOffer { offer_id, status: 1, furni_id: 40 + offer_id, item, price: 12, time_left_minutes: 90, average_price: 10, offer_count: 3 }
    }

    #[test]
    fn public_offers_round_trip_every_item_kind() {
        let offers = MarketplaceOffers {
            offers: vec![
                public(1, OfferItem::Floor { data: legacy("1", None), used: None }),
                public(2, OfferItem::Floor { data: legacy("0", None), used: Some(true) }),
                public(3, OfferItem::Wall { extra: "4".into() }),
                public(4, OfferItem::Unique { serial: 7, series: 50 }),
                public(5, OfferItem::Nft { product_code: "demo_nft".into(), kind: OFFER_FLOOR }),
            ],
            total: 9,
        };
        let b = body(|w| offers.write(w));
        assert_eq!(MarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), offers);
    }

    #[test]
    fn own_offers_drop_usage_and_read_the_status_time_of_closed_offers() {
        let open = OwnOffer {
            offer_id: 1,
            status: 1,
            furni_id: 8,
            item: OfferItem::Wall { extra: "2".into() },
            price: 5,
            time_left_minutes: 30,
            average_price: 0,
            status_time: None,
        };
        let sold = OwnOffer { offer_id: 2, status: 2, status_time: Some(1_700_000_000_000), ..open.clone() };
        let own = MarketplaceOwnOffers { credits_waiting: 14, offers: vec![open, sold] };
        let b = body(|w| own.write(w));
        assert_eq!(MarketplaceOwnOffers::parse(&mut Reader::new(&b)).unwrap(), own);
        let usable = body(|w| {
            w.int(0).int(1).int(3).int(1).int(OFFER_USABLE).int(9).int(0).str("1").bool(true).int(4).int(5).int(6);
        });
        let parsed = MarketplaceOwnOffers::parse(&mut Reader::new(&usable)).unwrap();
        assert_eq!(parsed.offers[0].item, OfferItem::Floor { data: legacy("1", None), used: None });
        assert_eq!(parsed.offers[0].furni_id, 9);
    }

    #[test]
    fn private_offers_round_trip_and_reject_nft_items() {
        let offers = PrivateMarketplaceOffers(vec![PrivateOffer {
            target_id: 3,
            owner_id: 4,
            offer_id: 5,
            status: 1,
            furni_id: 6,
            item: OfferItem::Floor { data: legacy("0", Some((2, 10))), used: Some(false) },
            price: 20,
            time_left_minutes: 60,
            average_price: 18,
        }]);
        let b = body(|w| offers.write(w));
        assert_eq!(PrivateMarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), offers);
        let nft = body(|w| {
            w.int(1).int(1).int(2).int(3).int(1).int(OFFER_NFT).int(4);
        });
        assert!(PrivateMarketplaceOffers::parse(&mut Reader::new(&nft)).is_err());
    }

    #[test]
    fn configuration_reads_the_optional_nft_block() {
        let mut config = MarketplaceConfiguration {
            enabled: true,
            commission: 1,
            token_batch_price: 1,
            token_batch_size: 5,
            offer_min_price: 1,
            offer_max_price: 10000,
            expiration_hours: 48,
            average_price_period: 7,
            selling_fee_percentage: 1,
            revenue_limit: 10000,
            half_tax_limit: 10000,
            nft: None,
        };
        let b = body(|w| config.write(w));
        assert_eq!(MarketplaceConfiguration::parse(&mut Reader::new(&b)).unwrap(), config);
        config.nft = Some(NftMarketplaceConfiguration { enabled: true, offer_min_price: 2, ..NftMarketplaceConfiguration::default() });
        let b = body(|w| config.write(w));
        assert_eq!(MarketplaceConfiguration::parse(&mut Reader::new(&b)).unwrap(), config);
    }

    #[test]
    fn item_stats_round_trip_with_and_without_the_furni_pair() {
        let stats = MarketplaceItemStats {
            average_price: 11,
            offer_count: 2,
            history_length: 30,
            history: vec![(-2, 10, 1), (-1, 12, 3)],
            furni: Some((1, 99)),
            lowest_current_price: 9,
            suggested_price: 10,
        };
        let b = body(|w| stats.write(w));
        assert_eq!(MarketplaceItemStats::parse(&mut Reader::new(&b)).unwrap(), stats);
        let nft = MarketplaceItemStats { furni: None, ..stats };
        let b = body(|w| nft.write(w));
        assert_eq!(MarketplaceItemStats::parse_nft(&mut Reader::new(&b)).unwrap(), nft);
    }

    #[test]
    fn requests_write_their_fields_in_wire_order() {
        let search = GetMarketplaceOffers {
            min_price: -1,
            max_price: 50,
            query: "chair".into(),
            sort: 3,
            combine_uniques: true,
            source: OfferSource::Furni,
        };
        let b = body(|w| search.write(w));
        assert_eq!(GetMarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), search);
        let stats = GetMarketplaceItemStats { category: 2, type_id: 4001, extra: Some(String::new()) };
        assert_eq!(
            body(|w| stats.write(w)),
            body(|w| {
                w.int(2).int(4001);
            })
        );
        let poster = GetMarketplaceItemStats { extra: Some("12".into()), ..stats };
        assert_eq!(GetMarketplaceItemStats::parse(&mut Reader::new(&body(|w| poster.write(w)))).unwrap(), poster);
        let private = MakePrivateOffer { offer: MakeOffer { price: 30, item_type: 1, refs: vec![7, 8] }, friend_id: 12 };
        assert_eq!(MakePrivateOffer::parse(&mut Reader::new(&body(|w| private.write(w)))).unwrap(), private);
    }
}
