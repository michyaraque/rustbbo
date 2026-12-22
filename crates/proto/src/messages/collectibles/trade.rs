use super::{CollectibleItem, list, write_list};
use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

empty_message!(GetNftTradeInventory);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddNftToTrade(pub Vec<i64>);

impl Outgoing for AddNftToTrade {
    const NAME: &'static str = "AddNftToTrade";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for id in &self.0 {
            w.int(*id as i32);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoveNftFromTrade(pub i64);

impl Outgoing for RemoveNftFromTrade {
    const NAME: &'static str = "RemoveNftFromTrade";
    fn write(&self, w: &mut Writer) {
        w.int(self.0 as i32);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilverFee(pub bool);

impl Outgoing for SilverFee {
    const NAME: &'static str = "SilverFee";
    fn write(&self, w: &mut Writer) {
        w.bool(self.0);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NftAsset {
    pub asset_id: i64,
    pub item: CollectibleItem,
}

impl NftAsset {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { asset_id: r.long()?, item: CollectibleItem::parse(r)? })
    }

    fn write(&self, w: &mut Writer) {
        w.long(self.asset_id);
        self.item.write(w);
    }
}

pub fn parse_nft_assets(r: &mut Reader) -> WireResult<Vec<NftAsset>> {
    list(r, NftAsset::parse)
}

pub fn write_nft_assets(w: &mut Writer, assets: &[NftAsset]) {
    write_list(w, assets, NftAsset::write);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeNftAssets {
    pub own: Vec<NftAsset>,
    pub other: Vec<NftAsset>,
}

impl TradeNftAssets {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { own: parse_nft_assets(r)?, other: parse_nft_assets(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        write_nft_assets(w, &self.own);
        write_nft_assets(w, &self.other);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TradeSilver {
    pub own: i32,
    pub other: i32,
}

impl TradeSilver {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { own: r.int()?, other: r.int()? })
    }
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn traded_assets_round_trip_on_both_sides() {
        let asset = |asset_id| NftAsset { asset_id, item: CollectibleItem { product_code: "nft_demo".into(), ..Default::default() } };
        let trade = TradeNftAssets { own: vec![asset(1), asset(2)], other: vec![asset(5_000_000_000)] };
        let bytes = body(|w| trade.write(w));
        assert_eq!(TradeNftAssets::parse(&mut Reader::new(&bytes)).unwrap(), trade);
    }
}
