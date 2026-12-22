use super::{Wallet, list, write_list};
use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

const FLOOR: i16 = 0;
const WALL: i16 = 1;
const CLOTHING: i16 = 2;
const MINTED: i16 = 1;

empty_message!(GetCollectibleMintableItemTypes, GetCollectibleMintingEnabled, GetMintTokenOffers);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCollectibleMintTokens(pub Wallet);

impl Outgoing for GetCollectibleMintTokens {
    const NAME: &'static str = "GetCollectibleMintTokens";
    fn write(&self, w: &mut Writer) {
        w.str(self.0.address());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MintItem {
    pub item_id: i32,
    pub wallet: Wallet,
}

impl Outgoing for MintItem {
    const NAME: &'static str = "MintItem";
    fn write(&self, w: &mut Writer) {
        w.int(self.item_id).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseMintToken {
    pub offer_id: i32,
    pub wallet: Wallet,
}

impl Outgoing for PurchaseMintToken {
    const NAME: &'static str = "PurchaseMintToken";
    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MintableKind {
    #[default]
    Floor,
    Wall,
    Clothing,
}

impl MintableKind {
    fn from_wire(kind: i16) -> Self {
        match kind {
            WALL => Self::Wall,
            CLOTHING => Self::Clothing,
            _ => Self::Floor,
        }
    }

    fn wire(self) -> i16 {
        match self {
            Self::Floor => FLOOR,
            Self::Wall => WALL,
            Self::Clothing => CLOTHING,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MintableItem {
    pub type_id: i32,
    pub start: i32,
    pub end: i32,
    pub region_locked: bool,
    pub price: i32,
    pub limited: bool,
    pub kind: MintableKind,
}

impl MintableItem {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            type_id: r.int()?,
            start: r.int()?,
            end: r.int()?,
            region_locked: r.bool()?,
            price: r.int()?,
            limited: r.bool()?,
            kind: MintableKind::from_wire(r.short()?),
        })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.type_id).int(self.start).int(self.end).bool(self.region_locked);
        w.int(self.price).bool(self.limited).short(self.kind.wire());
    }
}

pub fn parse_mintable_items(r: &mut Reader) -> WireResult<Vec<MintableItem>> {
    list(r, MintableItem::parse)
}

pub fn write_mintable_items(w: &mut Writer, items: &[MintableItem]) {
    write_list(w, items, MintableItem::write);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MintTokenOffer {
    pub offer_id: i32,
    pub product_code: String,
    pub silver: i32,
    pub tokens: i32,
}

impl MintTokenOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { offer_id: r.int()?, product_code: r.string()?, silver: r.int()?, tokens: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).str(&self.product_code).int(self.silver).int(self.tokens);
    }
}

pub fn parse_mint_token_offers(r: &mut Reader) -> WireResult<Vec<MintTokenOffer>> {
    list(r, MintTokenOffer::parse)
}

pub fn write_mint_token_offers(w: &mut Writer, offers: &[MintTokenOffer]) {
    write_list(w, offers, MintTokenOffer::write);
}

pub fn parse_mint_succeeded(r: &mut Reader) -> WireResult<bool> {
    Ok(r.short()? == MINTED)
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn mintable_items_and_token_offers_round_trip() {
        let items = [MintableKind::Floor, MintableKind::Wall, MintableKind::Clothing].map(|kind| MintableItem {
            type_id: 31,
            start: 100,
            end: 200,
            region_locked: true,
            price: 4,
            limited: false,
            kind,
        });
        let bytes = body(|w| write_mintable_items(w, &items));
        assert_eq!(parse_mintable_items(&mut Reader::new(&bytes)).unwrap(), items);
        let offers = vec![MintTokenOffer { offer_id: 1, product_code: "tokens_5".into(), silver: 50, tokens: 5 }];
        let bytes = body(|w| write_mint_token_offers(w, &offers));
        assert_eq!(parse_mint_token_offers(&mut Reader::new(&bytes)).unwrap(), offers);
    }

    #[test]
    fn only_the_first_result_means_the_item_was_minted() {
        let minted = [0, 1, 2].map(|code| {
            let bytes = body(|w| {
                w.short(code);
            });
            parse_mint_succeeded(&mut Reader::new(&bytes)).unwrap()
        });
        assert_eq!(minted, [false, true, false]);
    }
}
