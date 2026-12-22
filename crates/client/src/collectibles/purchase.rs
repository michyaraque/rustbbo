use proto::messages::{MintTokenOffer, NftStoreOffer, Wallet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectiblePurchase {
    Tokens { offer: MintTokenOffer, wallet: Wallet },
    Product { offer: NftStoreOffer, wallet: Wallet },
}
