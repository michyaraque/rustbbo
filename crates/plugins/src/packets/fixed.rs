use super::{Incoming, Outgoing};

impl Incoming {
    /// Whether a plugin can only see it or stop it: prices and trades are always shown as the hotel says them.
    pub const fn is_fixed(self) -> bool {
        matches!(
            self,
            Self::ActivityPoints
                | Self::BundleDiscountRuleset
                | Self::CatalogIndex
                | Self::CatalogPage
                | Self::ClubExtendOffer
                | Self::ClubOffers
                | Self::CollectibleMintTokenOffers
                | Self::CreditBalance
                | Self::EmeraldBalance
                | Self::FurniRentOrBuyoutOffer
                | Self::GiftWrappingConfiguration
                | Self::HabbiconShopData
                | Self::InClientLink
                | Self::MarketPlaceOffers
                | Self::MarketPlaceOwnOffers
                | Self::MarketplaceCanMakeOfferResult
                | Self::MarketplaceConfiguration
                | Self::MarketplaceItemStats
                | Self::NftMarketplaceItemStats
                | Self::NftStoreOffers
                | Self::NftTransferFee
                | Self::PaidNameChangeOffer
                | Self::PrivateMarketplaceOffersReceived
                | Self::PrivateMarketplaceOffersSent
                | Self::ProductOffer
                | Self::RentableSpaceStatus
                | Self::RewardTracks
                | Self::RoomAdPurchaseInfo
                | Self::SilverBalance
                | Self::TargetedOffer
                | Self::TradeNftAssets
                | Self::TradeSilverFee
                | Self::TradeSilverSet
                | Self::TradingAccept
                | Self::TradingConfirmation
                | Self::TradingItemList
                | Self::TradingOpen
                | Self::WiredContractContents
                | Self::WiredTradeInitiate
                | Self::WiredTradeItemsUpdate
        )
    }
}

impl Outgoing {
    /// Whether a plugin can only see it or stop it: what spends, sells or gives away is always done by you. To trade there is `Trade`,
    /// which the player has to allow.
    pub const fn is_fixed(self) -> bool {
        matches!(
            self,
            Self::AcceptTrading
                | Self::AddItemToTrade
                | Self::AddItemsToTrade
                | Self::AddNftToTrade
                | Self::BuyHabbicon
                | Self::BuyHabbiconCollection
                | Self::BuyMarketplaceOffer
                | Self::BuyMarketplaceTokens
                | Self::BuyNftMarketplaceOffer
                | Self::BuyPrivateMarketplaceOffer
                | Self::ChangeUserName
                | Self::ChangeUserNameInRoom
                | Self::ConfirmAcceptTrading
                | Self::ConfirmPetBreeding
                | Self::Craft
                | Self::CraftSecret
                | Self::CreateGuild
                | Self::CreditFurniRedeem
                | Self::DeactivateGuild
                | Self::DefaultSanction
                | Self::DeleteRoom
                | Self::ExtendRentOrBuyoutFurni
                | Self::ExtendRentOrBuyoutStripItem
                | Self::GiveStarGemToUser
                | Self::MakeNftMarketplaceOffer
                | Self::MakeOffer
                | Self::MakePrivateOffer
                | Self::MintItem
                | Self::ModAlert
                | Self::ModBan
                | Self::ModKick
                | Self::ModMessage
                | Self::ModMute
                | Self::ModToolSanction
                | Self::ModTradingLock
                | Self::ModerateMessage
                | Self::ModerateRoom
                | Self::ModerateThread
                | Self::ModeratorAction
                | Self::NftStorePurchase
                | Self::NftTransferAssets
                | Self::PublishPhoto
                | Self::PurchaseBasicMembershipExtension
                | Self::PurchaseFromCatalog
                | Self::PurchaseFromCatalogAsGift
                | Self::PurchaseMintToken
                | Self::PurchaseNameChange
                | Self::PurchasePhoto
                | Self::PurchaseRewardTrackPremium
                | Self::PurchaseRoomAd
                | Self::PurchaseSnowWarGameTokensOffer
                | Self::PurchaseTargetedOffer
                | Self::PurchaseVipMembershipExtension
                | Self::RecolorFurniture
                | Self::RecycleItems
                | Self::RentableSpaceRent
                | Self::ReplenishRespect
                | Self::SelfDonateItem
                | Self::SendPetToHoliday
                | Self::SilverFee
                | Self::StartAddingToChest
                | Self::UpgradeChest
                | Self::WiredTradeConfirm
                | Self::WiredUpdateContract
        )
    }
}
