use assets::gamedata::Furnidata;
use proto::messages::{CollectibleItem, NftAsset, TradeNftAssets, write_nft_assets};
use proto::wire::Reader;

use super::room::Sink;

const HANDLED: [&str; 4] = ["GetNftTradeInventory", "AddNftToTrade", "RemoveNftFromTrade", "SilverFee"];
const FEE: i32 = 10;
const PARTNER_SILVER: i32 = 8;
const FLOOR: i16 = 1;
const BADGE: i16 = 4;
const CHAT_STYLE: i16 = 9;
const PET: i16 = 10;
const PET_FIGURE: &str = "0 4 ffffff";
const OWNED: [(i16, &str, i64); 6] = [
    (FLOOR, "rare_dragonlamp*8", 3),
    (FLOOR, "chair_norja*4", 1),
    (PET, "0", 2),
    (BADGE, "ACH_Login5", 1),
    (CHAT_STYLE, "3", 1),
    (FLOOR, "bed_polyfon*2", 5),
];
const PARTNER_TOKEN: (i16, &str, i64) = (FLOOR, "table_norja_med*3", 2);

#[derive(Clone, Default)]
pub struct DemoTokens {
    owned: Vec<NftAsset>,
    partner: Vec<NftAsset>,
    offered: Vec<i64>,
    silver: i32,
}

fn tokens(furnidata: &Furnidata, first: i64, (product_type, name, count): (i16, &str, i64)) -> Vec<NftAsset> {
    let id = match product_type {
        FLOOR => furnidata.find_floor(name).map(|kind| kind.id.to_string()).unwrap_or_default(),
        _ => name.to_string(),
    };
    let item = CollectibleItem {
        product_type,
        pet_figure: if product_type == PET { PET_FIGURE.into() } else { String::new() },
        product_code: format!("demo_{product_type}_{id}"),
        item_type_id: id,
        ..CollectibleItem::default()
    };
    (first..first + count).map(|asset_id| NftAsset { asset_id, item: item.clone() }).collect()
}

impl DemoTokens {
    pub fn new(furnidata: &Furnidata) -> Self {
        let owned = OWNED.iter().zip(1..).flat_map(|(kind, group)| tokens(furnidata, group * 100, *kind)).collect();
        Self { owned, partner: tokens(furnidata, 9000, PARTNER_TOKEN), ..Self::default() }
    }

    pub fn handles(name: &str) -> bool {
        HANDLED.contains(&name)
    }

    pub fn start(&mut self) {
        self.offered.clear();
        self.silver = 0;
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetNftTradeInventory" => return out.send("TradeNftAssetInventory", |w| write_nft_assets(w, &self.owned)),
            "AddNftToTrade" => {
                for _ in 0..r.int().unwrap_or(0) {
                    let id = i64::from(r.int().unwrap_or(-1));
                    if self.owned.iter().any(|asset| asset.asset_id == id) && !self.offered.contains(&id) {
                        self.offered.push(id);
                    }
                }
            }
            "RemoveNftFromTrade" => {
                let id = i64::from(r.int().unwrap_or(-1));
                self.offered.retain(|offered| *offered != id);
            }
            _ => self.silver = (self.silver + if r.bool().unwrap_or(false) { 1 } else { -1 }).max(0),
        }
        self.send(out)
    }

    fn send(&self, out: &mut impl Sink) -> Result<(), String> {
        let trading = !self.offered.is_empty();
        let own = self.owned.iter().filter(|asset| self.offered.contains(&asset.asset_id)).cloned().collect();
        let assets = TradeNftAssets { own, other: if trading { self.partner.clone() } else { Vec::new() } };
        out.send("TradeNftAssets", |w| assets.write(w))?;
        out.send("TradeSilverFee", |w| {
            w.int(if trading { FEE } else { 0 });
        })?;
        out.send("TradeSilverSet", |w| {
            w.int(self.silver).int(if trading { PARTNER_SILVER } else { 0 });
        })
    }
}
