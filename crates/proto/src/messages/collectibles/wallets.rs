use std::fmt;

use super::list;
use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

empty_message!(GetCollectibleWalletAddresses, GetNftTransferFee);

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Wallet(String);

impl Wallet {
    pub fn new(address: impl Into<String>) -> Self {
        Self(address.into())
    }

    pub fn address(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn parse(r: &mut Reader) -> WireResult<Self> {
        r.string().map(Self)
    }
}

impl fmt::Debug for Wallet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Wallet(..)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NftTransferAssets(pub Wallet);

impl Outgoing for NftTransferAssets {
    const NAME: &'static str = "NftTransferAssets";
    fn write(&self, w: &mut Writer) {
        w.str(self.0.address());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalletAddresses {
    pub collector: Wallet,
    pub linked: Vec<Wallet>,
}

impl WalletAddresses {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { collector: Wallet::parse(r)?, linked: list(r, Wallet::parse)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(self.collector.address()).int(self.linked.len() as i32);
        for wallet in &self.linked {
            w.str(wallet.address());
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Wallet> {
        std::iter::once(&self.collector).filter(|wallet| !wallet.is_empty()).chain(&self.linked)
    }
}

pub fn parse_nft_transfer_result(r: &mut Reader) -> WireResult<i16> {
    r.short()
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn the_collector_wallet_comes_first_when_there_is_one() {
        let (collector, linked) = (Wallet::new("0xaaa"), Wallet::new("0xbbb"));
        let both = WalletAddresses { collector: collector.clone(), linked: vec![linked.clone()] };
        let bytes = body(|w| both.write(w));
        let parsed = WalletAddresses::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(parsed.all().collect::<Vec<_>>(), [&collector, &linked]);
        let without = WalletAddresses { collector: Wallet::default(), ..both };
        assert_eq!(without.all().collect::<Vec<_>>(), [&linked]);
    }

    #[test]
    fn wallets_never_reach_a_debug_line() {
        let wallets = WalletAddresses { collector: Wallet::new("0xaaa"), linked: vec![Wallet::new("0xbbb")] };
        assert!(!format!("{wallets:?}").contains("0x"));
    }
}
