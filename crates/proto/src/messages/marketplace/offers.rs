use super::super::StuffData;
use crate::wire::{Reader, WireError, WireResult, Writer};

pub const OFFER_FLOOR: i32 = 1;
pub const OFFER_WALL: i32 = 2;
const OFFER_UNIQUE: i32 = 3;
pub(super) const OFFER_USABLE: i32 = 4;
pub(super) const OFFER_NFT: i32 = 5;
const MAX_LIST_LENGTH: usize = 500;
const UNIQUE_FLAG: i32 = 256;
const STATUS_SOLD: i32 = 2;
const STATUS_EXPIRED: i32 = 3;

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
