use super::{CollectibleItem, Wallet, list, write_list};
use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

const FAILED: i16 = 1;

empty_message!(GetNftStoreOffers, GetNftCredits, GetSilver);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseNftStoreOffer {
    pub product_code: String,
    pub wallet: Wallet,
}

impl Outgoing for PurchaseNftStoreOffer {
    const NAME: &'static str = "NftStorePurchase";
    fn write(&self, w: &mut Writer) {
        w.str(&self.product_code).str(self.wallet.address());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NftStoreOffer {
    pub product_code: String,
    pub emeralds: i32,
    pub featured: bool,
    pub limited: bool,
    pub mint_limit: i32,
    pub minted: i32,
    pub item: CollectibleItem,
}

impl NftStoreOffer {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            product_code: r.string()?,
            emeralds: r.int()?,
            featured: r.bool()?,
            limited: r.bool()?,
            mint_limit: r.int()?,
            minted: r.int()?,
            item: CollectibleItem::parse(r)?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.product_code).int(self.emeralds).bool(self.featured).bool(self.limited);
        w.int(self.mint_limit).int(self.minted);
        self.item.write(w);
    }

    pub fn available(&self) -> bool {
        self.minted < self.mint_limit || self.mint_limit == -1
    }
}

pub fn parse_nft_store_offers(r: &mut Reader) -> WireResult<Vec<NftStoreOffer>> {
    list(r, NftStoreOffer::parse)
}

pub fn write_nft_store_offers(w: &mut Writer, offers: &[NftStoreOffer]) {
    write_list(w, offers, NftStoreOffer::write);
}

pub fn parse_nft_purchase_failed(r: &mut Reader) -> WireResult<bool> {
    Ok(r.short()? == FAILED)
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn store_offers_round_trip_and_sell_out_at_their_limit() {
        let offer = |mint_limit, minted| NftStoreOffer {
            product_code: "nft_demo".into(),
            emeralds: 40,
            limited: true,
            mint_limit,
            minted,
            ..NftStoreOffer::default()
        };
        let offers = vec![offer(10, 9), offer(10, 10), offer(-1, 500), offer(0, 0)];
        let bytes = body(|w| write_nft_store_offers(w, &offers));
        let parsed = parse_nft_store_offers(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(parsed, offers);
        assert_eq!(parsed.iter().map(NftStoreOffer::available).collect::<Vec<_>>(), [true, false, true, false]);
    }
}
