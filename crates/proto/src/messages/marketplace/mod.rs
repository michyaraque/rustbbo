mod configuration;
mod offers;
mod requests;
mod results;

pub use self::configuration::{MarketplaceConfiguration, MarketplaceItemStats, NftMarketplaceConfiguration};
pub use self::offers::{
    MarketplaceOffer, MarketplaceOffers, MarketplaceOwnOffers, OFFER_FLOOR, OFFER_WALL, OfferItem, OwnOffer, PrivateMarketplaceOffers,
    PrivateOffer,
};
pub use self::requests::{
    BuyMarketplaceOffer, BuyMarketplaceTokens, BuyNftMarketplaceOffer, BuyPrivateMarketplaceOffer, CancelAllMarketplaceOffers,
    CancelAllPrivateMarketplaceOffers, CancelMarketplaceOffer, CancelPrivateMarketplaceOffer, ClearMarketplaceOwnHistory,
    GetMarketplaceCanMakeOffer, GetMarketplaceConfiguration, GetMarketplaceItemStats, GetMarketplaceOffers, GetMarketplaceOwnOffers,
    GetNftMarketplaceItemStats, GetReceivedPrivateMarketplaceOffers, GetSentPrivateMarketplaceOffers, MakeNftMarketplaceOffer, MakeOffer,
    MakePrivateOffer, OfferSource, RedeemMarketplaceOfferCredits,
};
pub use self::results::{
    CancelledOffers, MarketplaceBuyOfferResult, MarketplaceCanMakeOfferResult, MarketplaceCancelOfferResult, NftMarketplaceBuyOfferResult,
    PrivateMarketplaceBuyOfferResult,
};

#[cfg(test)]
mod tests {
    use super::super::StuffData;
    use super::super::users::Outgoing;
    use super::offers::{OFFER_NFT, OFFER_USABLE};
    use super::*;
    use crate::wire::{Reader, Writer};

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn legacy(state: &str, serial: Option<(i32, i32)>) -> StuffData {
        StuffData { state: state.into(), unique_serial: serial, ..StuffData::default() }
    }

    fn public(offer_id: i32, item: OfferItem) -> MarketplaceOffer {
        MarketplaceOffer {
            offer_id,
            status: 1,
            furni_id: 40 + offer_id,
            item,
            price: 12,
            time_left_minutes: 90,
            average_price: 10,
            offer_count: 3,
        }
    }

    #[test]
    fn public_offers_round_trip_every_item_kind() {
        let offers = MarketplaceOffers {
            offers: vec![
                public(1, OfferItem::Floor { data: legacy("1", None), used: None }),
                public(2, OfferItem::Floor { data: legacy("0", None), used: Some(true) }),
                public(3, OfferItem::Wall { extra: "4".into() }),
                public(4, OfferItem::Unique { serial: 7, series: 50 }),
                public(5, OfferItem::Nft { product_code: "demo_nft".into(), kind: OFFER_FLOOR }),
            ],
            total: 9,
        };
        let b = body(|w| offers.write(w));
        assert_eq!(MarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), offers);
    }

    #[test]
    fn own_offers_drop_usage_and_read_the_status_time_of_closed_offers() {
        let open = OwnOffer {
            offer_id: 1,
            status: 1,
            furni_id: 8,
            item: OfferItem::Wall { extra: "2".into() },
            price: 5,
            time_left_minutes: 30,
            average_price: 0,
            status_time: None,
        };
        let sold = OwnOffer { offer_id: 2, status: 2, status_time: Some(1_700_000_000_000), ..open.clone() };
        let own = MarketplaceOwnOffers { credits_waiting: 14, offers: vec![open, sold] };
        let b = body(|w| own.write(w));
        assert_eq!(MarketplaceOwnOffers::parse(&mut Reader::new(&b)).unwrap(), own);
        let usable = body(|w| {
            w.int(0).int(1).int(3).int(1).int(OFFER_USABLE).int(9).int(0).str("1").bool(true).int(4).int(5).int(6);
        });
        let parsed = MarketplaceOwnOffers::parse(&mut Reader::new(&usable)).unwrap();
        assert_eq!(parsed.offers[0].item, OfferItem::Floor { data: legacy("1", None), used: None });
        assert_eq!(parsed.offers[0].furni_id, 9);
    }

    #[test]
    fn private_offers_round_trip_and_reject_nft_items() {
        let offers = PrivateMarketplaceOffers(vec![PrivateOffer {
            target_id: 3,
            owner_id: 4,
            offer_id: 5,
            status: 1,
            furni_id: 6,
            item: OfferItem::Floor { data: legacy("0", Some((2, 10))), used: Some(false) },
            price: 20,
            time_left_minutes: 60,
            average_price: 18,
        }]);
        let b = body(|w| offers.write(w));
        assert_eq!(PrivateMarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), offers);
        let nft = body(|w| {
            w.int(1).int(1).int(2).int(3).int(1).int(OFFER_NFT).int(4);
        });
        assert!(PrivateMarketplaceOffers::parse(&mut Reader::new(&nft)).is_err());
    }

    #[test]
    fn configuration_reads_the_optional_nft_block() {
        let mut config = MarketplaceConfiguration {
            enabled: true,
            commission: 1,
            token_batch_price: 1,
            token_batch_size: 5,
            offer_min_price: 1,
            offer_max_price: 10000,
            expiration_hours: 48,
            average_price_period: 7,
            selling_fee_percentage: 1,
            revenue_limit: 10000,
            half_tax_limit: 10000,
            nft: None,
        };
        let b = body(|w| config.write(w));
        assert_eq!(MarketplaceConfiguration::parse(&mut Reader::new(&b)).unwrap(), config);
        config.nft = Some(NftMarketplaceConfiguration { enabled: true, offer_min_price: 2, ..NftMarketplaceConfiguration::default() });
        let b = body(|w| config.write(w));
        assert_eq!(MarketplaceConfiguration::parse(&mut Reader::new(&b)).unwrap(), config);
    }

    #[test]
    fn item_stats_round_trip_with_and_without_the_furni_pair() {
        let stats = MarketplaceItemStats {
            average_price: 11,
            offer_count: 2,
            history_length: 30,
            history: vec![(-2, 10, 1), (-1, 12, 3)],
            furni: Some((1, 99)),
            lowest_current_price: 9,
            suggested_price: 10,
        };
        let b = body(|w| stats.write(w));
        assert_eq!(MarketplaceItemStats::parse(&mut Reader::new(&b)).unwrap(), stats);
        let nft = MarketplaceItemStats { furni: None, ..stats };
        let b = body(|w| nft.write(w));
        assert_eq!(MarketplaceItemStats::parse_nft(&mut Reader::new(&b)).unwrap(), nft);
    }

    #[test]
    fn requests_write_their_fields_in_wire_order() {
        let search = GetMarketplaceOffers {
            min_price: -1,
            max_price: 50,
            query: "chair".into(),
            sort: 3,
            combine_uniques: true,
            source: OfferSource::Furni,
        };
        let b = body(|w| search.write(w));
        assert_eq!(GetMarketplaceOffers::parse(&mut Reader::new(&b)).unwrap(), search);
        let stats = GetMarketplaceItemStats { category: 2, type_id: 4001, extra: Some(String::new()) };
        assert_eq!(
            body(|w| stats.write(w)),
            body(|w| {
                w.int(2).int(4001);
            })
        );
        let poster = GetMarketplaceItemStats { extra: Some("12".into()), ..stats };
        assert_eq!(GetMarketplaceItemStats::parse(&mut Reader::new(&body(|w| poster.write(w)))).unwrap(), poster);
        let private = MakePrivateOffer { offer: MakeOffer { price: 30, item_type: 1, refs: vec![7, 8] }, friend_id: 12 };
        assert_eq!(MakePrivateOffer::parse(&mut Reader::new(&body(|w| private.write(w)))).unwrap(), private);
    }
}
