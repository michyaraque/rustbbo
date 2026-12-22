use assets::gamedata::Furnidata;
use proto::messages::{
    CollectibleItem, CollectionClaimResult, CollectorScore, ItemClaim, LootBoxState, MintTokenOffer, MintableItem, MintableKind, NftClaim,
    NftCollection, NftStoreOffer, Prize, Wallet, WalletAddresses, write_mint_token_offers, write_mintable_items, write_nft_claims,
    write_nft_collections, write_nft_store_offers,
};
use proto::wire::{Reader, Writer};

use super::room::Sink;
use super::stock::Stocked;

pub const HANDLED: [&str; 20] = [
    "GetNftCredits",
    "GetSilver",
    "GetCollectibleWalletAddresses",
    "GetCollectorScore",
    "GetNftCollections",
    "NftCollectiblesClaimBonusItem",
    "NftCollectiblesClaimRewardItem",
    "GetCollectibleMintableItemTypes",
    "GetCollectibleMintingEnabled",
    "GetCollectibleMintTokens",
    "GetMintTokenOffers",
    "MintItem",
    "PurchaseMintToken",
    "GetNftStoreOffers",
    "NftStorePurchase",
    "GetNftTransferFee",
    "NftTransferAssets",
    "GetNftClaims",
    "ClaimNftClaims",
    "RedeemNftLootBox",
];

const COLLECTOR_WALLET: &str = "0x00000000000000000000000000000000000000aa";
const LINKED_WALLET: &str = "0x00000000000000000000000000000000000000bb";
const DAY_MS: i64 = 86_400_000;
const USER_ID: i32 = 1;
const OTHER_ID: i32 = 77;
const TRANSFER_FEE: i32 = 25;
const CROWD: usize = 60;
const FLOOR: i16 = 1;
const EFFECT: i16 = 2;
const BADGE: i16 = 4;
const CHAT_STYLE: i16 = 9;
const PET: i16 = 10;
const CLOTHING: i16 = 11;
const PET_FIGURE: &str = "0 4 ffffff";
const SHIRT_SET: i32 = 3030;

const WORN_TOKEN: &str = "4211";
const PURCHASABLE_CLOTHING: i32 = 23;
const WORN_SETS: usize = 2;

pub fn worn_sets(furnidata: &Furnidata) -> Vec<i32> {
    let clothes = furnidata.types().filter(|(furni, wall)| !wall && furni.special_type == PURCHASABLE_CLOTHING);
    clothes.filter_map(|(furni, _)| furni.custom_params.split(',').next()?.trim().parse().ok()).take(WORN_SETS).collect()
}

pub fn write_worn(w: &mut Writer, sets: &[i32]) {
    w.str(WORN_TOKEN).int(sets.len() as i32);
    for (index, set) in sets.iter().enumerate() {
        w.int(*set).int(17 + index as i32).int(500);
    }
}

pub struct DemoCollectibles {
    silver: i32,
    emeralds: i32,
    tokens: i32,
    furni: Vec<i32>,
    mintable: Vec<(i32, bool)>,
    claimed: bool,
}

fn item(product_type: i16, id: &str, rarity: &str, amount: i32) -> CollectibleItem {
    CollectibleItem {
        product_type,
        item_type_id: id.into(),
        score: 5 + amount * 10,
        amount,
        pet_figure: if product_type == PET { PET_FIGURE.into() } else { String::new() },
        figure_set_ids: if product_type == CLOTHING { vec![SHIRT_SET] } else { Vec::new() },
        product_code: format!("demo_{product_type}_{id}"),
        rarity: rarity.into(),
    }
}

impl DemoCollectibles {
    pub fn new(stock: &[Stocked]) -> Self {
        let mut furni: Vec<i32> = Vec::new();
        let mut mintable: Vec<(i32, bool)> = Vec::new();
        for item in stock {
            if !mintable.contains(&(item.kind.id, item.wall)) {
                mintable.push((item.kind.id, item.wall));
            }
            if !item.wall && !furni.contains(&item.kind.id) {
                furni.push(item.kind.id);
            }
        }
        mintable.truncate(CROWD);
        Self { silver: 480, emeralds: 1250, tokens: 7, furni, mintable, claimed: false }
    }

    fn furni(&self, index: usize) -> String {
        self.furni.get(index % self.furni.len().max(1)).copied().unwrap_or(1).to_string()
    }

    fn samples(&self) -> Vec<CollectibleItem> {
        vec![
            item(FLOOR, &self.furni(0), "common", 2),
            item(FLOOR, &self.furni(1), "uncommon", 0),
            item(CLOTHING, &self.furni(2), "rare", 1),
            item(BADGE, "ACH_Login5", "epic", 0),
            item(PET, "0", "legendary", 3),
            item(CHAT_STYLE, "3", "rare", 1),
            item(EFFECT, "4", "epic", 0),
            item(-1, "", "common", 0),
        ]
    }

    fn collections(&self) -> Vec<NftCollection> {
        let now = platform::clock::unix_millis();
        let prize = |item: CollectibleItem, claimed: i32, status: i16| Prize {
            item,
            claim: ItemClaim { claim_id: "demo".into(), claimed, limit: 1, status },
            claiming: false,
        };
        let collection = |index: i32, name: &str, items: Vec<CollectibleItem>| NftCollection {
            items,
            id: format!("demo_{index}"),
            name: name.into(),
            score: index * 20,
            total_score: 200,
            boost_score: 50,
            bonus: None,
            reward: None,
            released_ms: -1,
            snapshot_ms: -1,
            status: 0,
        };
        let owned = |amount: i32| (0..5).map(|index| item(FLOOR, &self.furni(index), "rare", amount)).collect::<Vec<_>>();
        let mut collections = vec![
            NftCollection {
                bonus: Some(prize(item(FLOOR, &self.furni(3), "epic", 0), 0, 0)),
                released_ms: now - 10 * DAY_MS,
                snapshot_ms: now + 5 * DAY_MS,
                ..collection(1, "Demo lounge", owned(1))
            },
            collection(2, "Demo mix", self.samples()),
            NftCollection {
                bonus: Some(prize(item(BADGE, "ACH_Login1", "rare", 0), 0, 1)),
                released_ms: now - 10 * DAY_MS,
                snapshot_ms: now - DAY_MS,
                ..collection(3, "Demo garden", owned(0))
            },
            NftCollection { reward: Some(prize(item(CLOTHING, "1", "rare", 0), 0, 0)), ..collection(4, "Demo wardrobe", owned(2)) },
        ];
        let crowd = (0..400).map(|index| item(FLOOR, &self.furni(index), "common", (index % 3) as i32)).collect();
        collections.push(collection(5, "Demo warehouse", crowd));
        collections.extend((6..24).map(|index| collection(index, &format!("Demo set {index}"), owned(index % 2))));
        collections
    }

    fn offers(&self) -> Vec<NftStoreOffer> {
        let samples = self.samples().into_iter().enumerate();
        samples
            .map(|(index, item)| {
                let limited = index % 3 == 0;
                NftStoreOffer {
                    product_code: item.product_code.clone(),
                    emeralds: 100 + index as i32 * 300,
                    limited,
                    mint_limit: if limited { 100 } else { -1 },
                    minted: if index == 3 { 100 } else { 37 },
                    item,
                    ..NftStoreOffer::default()
                }
            })
            .collect()
    }

    fn mintables(&self) -> Vec<MintableItem> {
        let now = (platform::clock::unix_millis() / 1000) as i32;
        let day = (DAY_MS / 1000) as i32;
        let owned = self.mintable.iter().enumerate().map(|(index, &(type_id, wall))| MintableItem {
            type_id,
            start: now - 5 * day,
            end: if index == 2 { now - day } else { now + 9 * day },
            region_locked: index == 1,
            price: 1 + index as i32 * 3,
            limited: false,
            kind: if wall { MintableKind::Wall } else { MintableKind::Floor },
        });
        let missing = MintableItem { type_id: 13, start: now - day, end: now + day, price: 1, ..MintableItem::default() };
        owned.chain([missing]).collect()
    }

    fn balances(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("SilverBalance", |w| {
            w.int(self.silver);
        })?;
        out.send("EmeraldBalance", |w| {
            w.int(self.emeralds);
        })
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let text = |r: &mut Reader| r.string().map_err(|e| e.to_string());
        match name {
            "GetNftCredits" => Ok(()),
            "GetSilver" => self.balances(out),
            "GetCollectibleWalletAddresses" => {
                let wallets = WalletAddresses { collector: Wallet::new(COLLECTOR_WALLET), linked: vec![Wallet::new(LINKED_WALLET)] };
                out.send("CollectibleWalletAddresses", |w| wallets.write(w))
            }
            "GetCollectorScore" => out.send("NftCollectionsScore", |w| CollectorScore { score: 1240, highest: 2310, level: 12 }.write(w)),
            "GetNftCollections" => out.send("NftCollections", |w| write_nft_collections(w, &self.collections())),
            "NftCollectiblesClaimBonusItem" | "NftCollectiblesClaimRewardItem" => {
                let result = CollectionClaimResult { collection_id: text(r)?, wallet: Wallet::new(text(r)?), success: true };
                let reply = if name == "NftCollectiblesClaimBonusItem" { "NftBonusItemClaimResult" } else { "NftRewardItemClaimResult" };
                out.send(reply, |w| result.write(w))
            }
            "GetCollectibleMintableItemTypes" => out.send("CollectableMintableItemTypes", |w| write_mintable_items(w, &self.mintables())),
            "GetCollectibleMintingEnabled" => out.send("CollectibleMintingEnabled", |w| {
                w.bool(true);
            }),
            "GetCollectibleMintTokens" => self.send_tokens(out),
            "GetMintTokenOffers" => {
                let offers = [(1, 5, 50), (2, 25, 200), (3, 100, 700)].map(|(offer_id, tokens, silver)| MintTokenOffer {
                    offer_id,
                    product_code: format!("mint_tokens_{tokens}"),
                    silver,
                    tokens,
                });
                out.send("CollectibleMintTokenOffers", |w| write_mint_token_offers(w, &offers))
            }
            "MintItem" => {
                let id = r.int().map_err(|e| e.to_string())?;
                self.tokens -= 1;
                out.send("FurniListRemove", |w| {
                    w.int(id);
                })?;
                self.send_tokens(out)?;
                out.send("CollectibleMintableItemResult", |w| {
                    w.short(1);
                })
            }
            "PurchaseMintToken" => {
                self.tokens += 5;
                self.silver -= 50;
                self.balances(out)?;
                self.send_tokens(out)?;
                out.send("PurchaseError", |w| {
                    w.int(0);
                })
            }
            "GetNftStoreOffers" => out.send("NftStoreOffers", |w| write_nft_store_offers(w, &self.offers())),
            "NftStorePurchase" => {
                self.emeralds -= 100;
                self.balances(out)?;
                out.send("NftStorePurchase", |w| {
                    w.short(0);
                })
            }
            "GetNftTransferFee" => out.send("NftTransferFee", |w| {
                w.int(TRANSFER_FEE);
            }),
            "NftTransferAssets" => out.send("NftTransferAssetsResult", |w| {
                w.short(0);
            }),
            "GetNftClaims" => {
                let wallet = text(r)?;
                let claims = if wallet == COLLECTOR_WALLET && !self.claimed { self.claims() } else { Vec::new() };
                out.send("NftClaims", |w| write_nft_claims(w, &claims))
            }
            "ClaimNftClaims" => {
                self.claimed = true;
                out.send("NftClaimResult", |w| {
                    w.short(0);
                })
            }
            _ => self.open_box(out, USER_ID),
        }
    }

    fn send_tokens(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("CollectibleMintTokenCount", |w| {
            w.int(self.tokens);
        })
    }

    fn claims(&self) -> Vec<NftClaim> {
        let valid_to_ms = platform::clock::unix_millis() + 30 * DAY_MS;
        let samples = self.samples().into_iter().chain((0..12).map(|index| item(FLOOR, &self.furni(index), "common", 0)));
        samples
            .enumerate()
            .map(|(index, item)| NftClaim {
                claim_id: format!("claim_{index}"),
                limit: 1 + index as i32 % 4,
                valid_to_ms,
                wallet: Wallet::new(COLLECTOR_WALLET),
                item,
                set_id: "demo_2".into(),
                set_name: "Demo mix".into(),
                ..NftClaim::default()
            })
            .collect()
    }

    fn open_box(&self, out: &mut impl Sink, opener_id: i32) -> Result<(), String> {
        let state = LootBoxState { started: false, opener_id, reward: item(FLOOR, &self.furni(1), "legendary", 1) };
        out.send("RedeemNftLootBoxState", |w| state.write(w))
    }

    pub fn command(&self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text {
            ":lootbox" => self.open_box(out, USER_ID)?,
            ":otherlootbox" => self.open_box(out, OTHER_ID)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
