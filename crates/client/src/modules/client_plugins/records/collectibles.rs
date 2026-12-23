use plugins::collectibles::{Collectible, Collection, CollectorScore};
use plugins::events::{Collections, Event};
use proto::messages::{self, CollectibleItem, NftCollection, Wallet, WalletAddresses, parse_nft_collections};
use proto::wire::{Reader, WireResult};

use crate::collectibles::names::item_name;
use crate::host::State;
use crate::modules::client_plugins::people::count;
use crate::modules::client_plugins::translate::answers::MINE;

/// The way to the collections: the hotel first says in which wallet they are. No plugin sees the wallet.
#[derive(Debug, Default)]
pub struct Collectibles {
    is_wanted: bool,
    wallet: Option<Wallet>,
    score: CollectorScore,
}

fn item(state: &State, item: &CollectibleItem) -> Collectible {
    let name = state.boot.as_ref().map(|boot| item_name(&boot.gamedata, item)).unwrap_or_default();
    Collectible { name, score: count(item.score), amount: count(item.amount), rarity: item.rarity.clone() }
}

fn collection(state: &State, found: &NftCollection) -> Collection {
    Collection {
        name: found.name.clone(),
        items: found.items.iter().map(|one| item(state, one)).collect(),
        score: count(found.score),
        total_score: count(found.total_score),
        has_prize: found.bonus_claimable() || found.reward_claimable(),
    }
}

impl Collectibles {
    pub fn want(&mut self) {
        self.is_wanted = true;
    }

    /// The wallet whose collections have to be asked for now.
    pub fn next_wallet(&mut self) -> Option<Wallet> {
        self.wallet.take()
    }

    pub fn hear(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "CollectibleWalletAddresses" if self.is_wanted => {
                self.is_wanted = false;
                self.wallet = Some(WalletAddresses::parse(r)?.all().next().cloned().unwrap_or_default());
            }
            "NftCollectionsScore" => {
                let found = messages::CollectorScore::parse(r)?;
                self.score = CollectorScore { score: count(found.score), highest: count(found.highest), level: count(found.level) };
            }
            _ => {}
        }
        Ok(())
    }

    pub fn answer(&self, state: &State, name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
        if name != "NftCollections" {
            return Ok(None);
        }
        let collections = parse_nft_collections(r)?.iter().map(|found| collection(state, found)).collect();
        Ok(Some((MINE, Collections { collections, score: self.score }.into())))
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::write_nft_collections;

    use super::*;
    use crate::engine::Engine;
    use crate::modules::client_plugins::translate::body_of;

    #[test]
    fn the_wallet_is_only_asked_for_once_and_when_it_is_wanted() {
        let mut collectibles = Collectibles::default();
        let wallets = body_of(|w| WalletAddresses { collector: Wallet::new("demo"), linked: Vec::new() }.write(w));
        let hear = |collectibles: &mut Collectibles| {
            collectibles.hear("CollectibleWalletAddresses", &mut Reader::new(&wallets)).expect("wallets");
            collectibles.next_wallet().is_some()
        };
        assert!(!hear(&mut collectibles));
        collectibles.want();
        assert_eq!((hear(&mut collectibles), hear(&mut collectibles)), (true, false));
    }

    #[test]
    fn a_collection_says_what_is_missing() {
        let engine = Engine::new(Default::default(), |_| {});
        let one = |amount| CollectibleItem { amount, score: 5, ..CollectibleItem::default() };
        let sent = NftCollection { name: "Birds".into(), items: vec![one(2), one(0)], ..NftCollection::default() };
        let body = body_of(|w| write_nft_collections(w, &[sent]));
        let found = Collectibles::default().answer(&engine.state, "NftCollections", &mut Reader::new(&body)).expect("collections");
        let Some((MINE, Event::Collections(found))) = found else { panic!("no collections") };
        let birds = &found.collections[0];
        assert_eq!((birds.name.as_str(), birds.collected(), birds.missing().count(), birds.is_complete()), ("Birds", 1, 1, false));
    }
}
