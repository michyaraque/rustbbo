use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{
    CancelledOffers, GetMarketplaceItemStats, GetMarketplaceOffers, MakeOffer, MakePrivateOffer, MarketplaceBuyOfferResult,
    NftMarketplaceConfiguration, MarketplaceCanMakeOfferResult, MarketplaceCancelOfferResult, MarketplaceConfiguration, MarketplaceItemStats, MarketplaceOffer,
    MarketplaceOffers, MarketplaceOwnOffers, NotEnoughBalance, OFFER_WALL, OfferItem, OfferSource, OwnOffer, PrivateMarketplaceBuyOfferResult,
    PrivateMarketplaceOffers, PrivateOffer, StuffData,
};
use proto::wire::Reader;

use super::catalog::DemoCatalog;
use super::messenger::FRIENDS;
use super::room::{DemoRoom, Sink};

const ME: i32 = 1;
const OPEN: i32 = 1;
const SOLD: i32 = 2;
const EXPIRED: i32 = 3;
const TOKENS: i32 = 5;
const LISTING_MINUTES: i32 = 48 * 60;
const STATUS_TIME: i64 = 1_765_000_000_000;
const HISTORY_DAYS: i32 = 30;
const HISTORY_STEP: usize = 3;
const CONFIGURATION: MarketplaceConfiguration = MarketplaceConfiguration {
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
    nft: Some(NftMarketplaceConfiguration {
        enabled: true,
        offer_min_price: 5,
        offer_max_price: 5000,
        expiration_minutes: 2880,
        average_price_period: 7,
        selling_fee_percentage: 2,
        half_tax_limit: 20000,
    }),
};
const MARKET: [Listed; 7] = [
    Listed { class: "rare_dragonlamp*8", wall: false, price: 2400, count: 3, average: 2500, traded: 4, serial: None },
    Listed { class: "chair_norja", wall: false, price: 4, count: 12, average: 3, traded: 20, serial: None },
    Listed { class: "couch_norja", wall: false, price: 6, count: 5, average: 5, traded: 8, serial: None },
    Listed { class: "plant_yukka", wall: false, price: 2, count: 9, average: 2, traded: 11, serial: None },
    Listed { class: "bed_polyfon*2", wall: false, price: 5, count: 2, average: 0, traded: 0, serial: None },
    Listed { class: "hc_wall_lamp", wall: true, price: 3, count: 4, average: 3, traded: 2, serial: None },
    Listed { class: "rare_icecream*1", wall: false, price: 900, count: 1, average: 850, traded: 1, serial: Some((7, 50)) },
];
const OWN: [(&str, bool, i32, i32); 3] = [("plant_pineapple", false, 3, OPEN), ("chair_norja*4", false, 4, SOLD), ("wallmirror", true, 2, EXPIRED)];
const RECEIVED: [(i32, &str, i32); 2] = [(2, "table_norja_med*3", 7), (3, "plant_fruittree", 3)];
const SENT: [(i32, &str, i32, i32); 2] = [(4, "chair_norja*2", 5, OPEN), (3, "bed_polyfon_one", 4, SOLD)];
const TOKEN_STATS: (i32, i32, i32) = (120, 95, 90);
const HANDLED: [&str; 20] = [
    "GetNftMarketplaceItemStats",
    "MakeNftMarketplaceOffer",
    "GetMarketplaceConfiguration",
    "GetMarketplaceOffers",
    "GetMarketplaceOwnOffers",
    "BuyMarketplaceOffer",
    "CancelMarketplaceOffer",
    "CancelAllMarketplaceOffers",
    "ClearMarketplaceOwnHistory",
    "GetMarketplaceItemStats",
    "GetMarketplaceCanMakeOffer",
    "BuyMarketplaceTokens",
    "MakeOffer",
    "MakePrivateOffer",
    "GetReceivedPrivateMarketplaceOffers",
    "GetSentPrivateMarketplaceOffers",
    "BuyPrivateMarketplaceOffer",
    "CancelPrivateMarketplaceOffer",
    "CancelAllPrivateMarketplaceOffers",
    "RedeemMarketplaceOfferCredits",
];

struct Listed {
    class: &'static str,
    wall: bool,
    price: i32,
    count: i32,
    average: i32,
    traded: i32,
    serial: Option<(i32, i32)>,
}

#[derive(Clone)]
struct Listing {
    offer_id: i32,
    kind: FurniType,
    wall: bool,
    price: i32,
    count: i32,
    average: i32,
    traded: i32,
    serial: Option<(i32, i32)>,
}

#[derive(Clone)]
struct Own {
    offer_id: i32,
    kind: FurniType,
    wall: bool,
    price: i32,
    status: i32,
}

#[derive(Clone)]
struct Private {
    offer_id: i32,
    other: i32,
    kind: FurniType,
    price: i32,
    status: i32,
}

#[derive(Clone)]
pub struct DemoMarketplace {
    listings: Vec<Listing>,
    own: Vec<Own>,
    received: Vec<Private>,
    sent: Vec<Private>,
    tokens: i32,
    next_id: i32,
}

fn find(furnidata: &Furnidata, class: &str, wall: bool) -> Option<FurniType> {
    if wall { furnidata.find_wall(class) } else { furnidata.find_floor(class) }.cloned()
}

fn item(wall: bool, serial: Option<(i32, i32)>) -> OfferItem {
    match (wall, serial) {
        (true, _) => OfferItem::Wall { extra: String::new() },
        (false, Some((serial, series))) => OfferItem::Unique { serial, series },
        (false, None) => OfferItem::Floor { data: StuffData { state: "0".into(), ..StuffData::default() }, used: None },
    }
}

impl DemoMarketplace {
    pub fn new(furnidata: &Furnidata) -> Self {
        let mut next_id = 1;
        let mut id = || {
            next_id += 1;
            next_id
        };
        let listings = MARKET
            .iter()
            .filter_map(|l| {
                let kind = find(furnidata, l.class, l.wall)?;
                Some(Listing {
                    offer_id: id(),
                    kind,
                    wall: l.wall,
                    price: l.price,
                    count: l.count,
                    average: l.average,
                    traded: l.traded,
                    serial: l.serial,
                })
            })
            .collect();
        let own = OWN
            .iter()
            .filter_map(|&(class, wall, price, status)| Some(Own { offer_id: id(), kind: find(furnidata, class, wall)?, wall, price, status }))
            .collect();
        let received = RECEIVED
            .iter()
            .filter_map(|&(other, class, price)| {
                Some(Private { offer_id: id(), other, kind: find(furnidata, class, false)?, price, status: OPEN })
            })
            .collect();
        let sent = SENT
            .iter()
            .filter_map(|&(other, class, price, status)| {
                Some(Private { offer_id: id(), other, kind: find(furnidata, class, false)?, price, status })
            })
            .collect();
        Self { listings, own, received, sent, tokens: TOKENS, next_id: id() }
    }

    pub fn handles(name: &str) -> bool {
        HANDLED.contains(&name)
    }

    pub fn handle(
        &mut self,
        out: &mut impl Sink,
        room: &mut DemoRoom,
        catalog: &mut DemoCatalog,
        name: &str,
        r: &mut Reader,
    ) -> Result<(), String> {
        match name {
            "GetMarketplaceConfiguration" => out.send("MarketplaceConfiguration", |w| CONFIGURATION.write(w)),
            "GetMarketplaceOffers" => match GetMarketplaceOffers::parse(r) {
                Ok(search) => self.send_offers(out, &search),
                Err(_) => Ok(()),
            },
            "GetMarketplaceOwnOffers" => self.send_own(out, r.int().unwrap_or(OPEN)),
            "BuyMarketplaceOffer" => self.buy(out, room, catalog, r.int().unwrap_or(-1)),
            "CancelMarketplaceOffer" => self.cancel(out, room, r.int().unwrap_or(-1)),
            "CancelAllMarketplaceOffers" => self.cancel_all(out, room),
            "ClearMarketplaceOwnHistory" => {
                let status = r.int().unwrap_or(-1);
                self.own.retain(|o| o.status != status);
                out.send("MarketplaceClearOwnHistoryResult", |w| {
                    w.bool(true);
                })
            }
            "GetMarketplaceItemStats" => match GetMarketplaceItemStats::parse(r) {
                Ok(request) => self.send_stats(out, &request),
                Err(_) => Ok(()),
            },
            "GetNftMarketplaceItemStats" => {
                let (average_price, lowest_current_price, suggested_price) = TOKEN_STATS;
                let stats = MarketplaceItemStats { average_price, lowest_current_price, suggested_price, ..MarketplaceItemStats::default() };
                out.send("NftMarketplaceItemStats", |w| stats.write(w))
            }
            "MakeNftMarketplaceOffer" => out.send("NftMarketplaceMakeOfferResult", |w| {
                w.int(1);
            }),
            "GetMarketplaceCanMakeOffer" => self.send_can_make_offer(out),
            "BuyMarketplaceTokens" => self.buy_tokens(out, catalog),
            "MakeOffer" => match MakeOffer::parse(r) {
                Ok(offer) => self.make_offer(out, room, &offer, None),
                Err(_) => Ok(()),
            },
            "MakePrivateOffer" => match MakePrivateOffer::parse(r) {
                Ok(p) => self.make_offer(out, room, &p.offer, Some(p.friend_id)),
                Err(_) => Ok(()),
            },
            "GetReceivedPrivateMarketplaceOffers" => self.send_private(out, "PrivateMarketplaceOffersReceived", false),
            "GetSentPrivateMarketplaceOffers" => self.send_private(out, "PrivateMarketplaceOffersSent", true),
            "BuyPrivateMarketplaceOffer" => self.buy_private(out, room, catalog, r.int().unwrap_or(-1)),
            "CancelPrivateMarketplaceOffer" => {
                let id = r.int().unwrap_or(-1);
                self.cancel_private(out, room, |p| p.offer_id == id)
            }
            "CancelAllPrivateMarketplaceOffers" => self.cancel_private(out, room, |_| true),
            _ => Ok(()),
        }
    }

    fn send_offers(&self, out: &mut impl Sink, search: &GetMarketplaceOffers) -> Result<(), String> {
        let query = search.query.trim().to_lowercase();
        let mut found: Vec<&Listing> = self
            .listings
            .iter()
            .filter(|l| search.min_price < 0 || l.price >= search.min_price)
            .filter(|l| search.max_price < 0 || l.price <= search.max_price)
            .filter(|l| query.is_empty() || l.kind.name.to_lowercase().contains(&query) || l.kind.classname.contains(&query))
            .filter(|l| match search.source {
                OfferSource::All => true,
                OfferSource::Collectibles => l.serial.is_some(),
                OfferSource::Furni => l.serial.is_none(),
            })
            .collect();
        match search.sort {
            1 => found.sort_by_key(|l| -l.price),
            2 => found.sort_by_key(|l| l.price),
            3 => found.sort_by_key(|l| -l.traded),
            4 => found.sort_by_key(|l| l.traded),
            5 => found.sort_by_key(|l| -l.count),
            6 => found.sort_by_key(|l| l.count),
            _ => {}
        }
        let offers = MarketplaceOffers {
            offers: found
                .iter()
                .map(|l| MarketplaceOffer {
                    offer_id: l.offer_id,
                    status: OPEN,
                    furni_id: l.kind.id,
                    item: item(l.wall, l.serial),
                    price: l.price,
                    time_left_minutes: LISTING_MINUTES,
                    average_price: l.average,
                    offer_count: l.count,
                })
                .collect(),
            total: found.len() as i32,
        };
        out.send("MarketPlaceOffers", |w| offers.write(w))
    }

    fn send_own(&self, out: &mut impl Sink, status: i32) -> Result<(), String> {
        let credits_waiting = self.own.iter().filter(|o| o.status == SOLD).map(|o| o.price).sum();
        let own = MarketplaceOwnOffers {
            credits_waiting,
            offers: self
                .own
                .iter()
                .filter(|o| o.status == status)
                .map(|o| OwnOffer {
                    offer_id: o.offer_id,
                    status: o.status,
                    furni_id: o.kind.id,
                    item: item(o.wall, None),
                    price: o.price,
                    time_left_minutes: if o.status == OPEN { LISTING_MINUTES - 75 } else { 0 },
                    average_price: o.price,
                    status_time: (o.status != OPEN).then_some(STATUS_TIME),
                })
                .collect(),
        };
        out.send("MarketPlaceOwnOffers", |w| own.write(w))
    }

    fn not_enough(out: &mut impl Sink) -> Result<(), String> {
        out.send("NotEnoughBalance", |w| NotEnoughBalance { credits: true, points: false, points_type: None }.write(w))
    }

    fn buy(&mut self, out: &mut impl Sink, room: &mut DemoRoom, catalog: &mut DemoCatalog, id: i32) -> Result<(), String> {
        let Some(index) = self.listings.iter().position(|l| l.offer_id == id) else {
            return out.send("MarketplaceBuyOfferResult", |w| MarketplaceBuyOfferResult { result: 2, offer_id: id, new_price: 0, requested_offer_id: id }.write(w));
        };
        let listing = self.listings[index].clone();
        if listing.price > catalog.credits {
            return out.send("MarketplaceBuyOfferResult", |w| {
                MarketplaceBuyOfferResult { result: 4, offer_id: id, new_price: listing.price, requested_offer_id: id }.write(w)
            });
        }
        catalog.credits -= listing.price;
        let l = &mut self.listings[index];
        l.count -= 1;
        l.traded += 1;
        if l.count <= 0 {
            self.listings.remove(index);
        }
        room.receive(out, &listing.kind, listing.wall, 1)?;
        out.send("MarketplaceBuyOfferResult", |w| {
            MarketplaceBuyOfferResult { result: 1, offer_id: id, new_price: listing.price, requested_offer_id: id }.write(w)
        })?;
        catalog.send_balance(out)
    }

    fn cancel(&mut self, out: &mut impl Sink, room: &mut DemoRoom, id: i32) -> Result<(), String> {
        let found = self.own.iter().position(|o| o.offer_id == id && o.status != SOLD);
        if let Some(index) = found {
            let own = self.own.remove(index);
            room.receive(out, &own.kind, own.wall, 1)?;
        }
        out.send("MarketplaceCancelOfferResult", |w| MarketplaceCancelOfferResult { offer_id: id, success: found.is_some() }.write(w))
    }

    fn cancel_all(&mut self, out: &mut impl Sink, room: &mut DemoRoom) -> Result<(), String> {
        let (open, rest): (Vec<Own>, Vec<Own>) = std::mem::take(&mut self.own).into_iter().partition(|o| o.status == OPEN);
        self.own = rest;
        for o in &open {
            room.receive(out, &o.kind, o.wall, 1)?;
        }
        let result = CancelledOffers { offer_ids: open.iter().map(|o| o.offer_id).collect(), success: true };
        out.send("MarketplaceCancelAllOffersResult", |w| result.write(w))
    }

    fn send_stats(&self, out: &mut impl Sink, request: &GetMarketplaceItemStats) -> Result<(), String> {
        let same = || self.listings.iter().filter(|l| l.kind.id == request.type_id);
        let lowest = same().map(|l| l.price).min().unwrap_or(0);
        let average = same().map(|l| l.average).max().unwrap_or(lowest);
        let base = average.max(1);
        let history = (-(HISTORY_DAYS - 1)..=0)
            .step_by(HISTORY_STEP)
            .map(|day| (day, base + (day + request.type_id).rem_euclid(5) - 2, (day + request.type_id).rem_euclid(4) + 1))
            .collect();
        let stats = MarketplaceItemStats {
            average_price: average,
            offer_count: same().map(|l| l.count).sum(),
            history_length: HISTORY_DAYS,
            history,
            furni: Some((request.category, request.type_id)),
            lowest_current_price: lowest,
            suggested_price: average.max(lowest),
        };
        out.send("MarketplaceItemStats", |w| stats.write(w))
    }

    fn send_can_make_offer(&self, out: &mut impl Sink) -> Result<(), String> {
        let result = MarketplaceCanMakeOfferResult { result: if self.tokens > 0 { 1 } else { 4 }, token_count: self.tokens };
        out.send("MarketplaceCanMakeOfferResult", |w| result.write(w))
    }

    fn buy_tokens(&mut self, out: &mut impl Sink, catalog: &mut DemoCatalog) -> Result<(), String> {
        if CONFIGURATION.token_batch_price > catalog.credits {
            return Self::not_enough(out);
        }
        catalog.credits -= CONFIGURATION.token_batch_price;
        self.tokens += CONFIGURATION.token_batch_size;
        catalog.send_balance(out)?;
        self.send_can_make_offer(out)
    }

    fn make_offer(&mut self, out: &mut impl Sink, room: &mut DemoRoom, offer: &MakeOffer, friend: Option<i32>) -> Result<(), String> {
        let result = if !(CONFIGURATION.offer_min_price..=CONFIGURATION.offer_max_price).contains(&offer.price) {
            2
        } else if friend.is_some_and(|f| !FRIENDS.iter().any(|(id, ..)| *id == f)) {
            7
        } else {
            1
        };
        if result == 1 {
            self.tokens = (self.tokens - 1).max(0);
            for &ref_id in &offer.refs {
                let Some(index) = room.stock.iter().position(|s| s.id == ref_id && (s.wall == (offer.item_type == OFFER_WALL))) else {
                    continue;
                };
                let stocked = room.stock.remove(index);
                out.send("FurniListRemove", |w| {
                    w.int(stocked.id);
                })?;
                self.next_id += 1;
                let offer_id = self.next_id;
                match friend {
                    Some(other) => self.sent.push(Private { offer_id, other, kind: stocked.kind, price: offer.price, status: OPEN }),
                    None => self.own.push(Own { offer_id, kind: stocked.kind, wall: stocked.wall, price: offer.price, status: OPEN }),
                }
            }
        }
        let name = if friend.is_some() { "MarketplaceMakePrivateOfferResult" } else { "MarketplaceMakeOfferResult" };
        out.send(name, |w| {
            w.int(result);
        })
    }

    fn send_private(&self, out: &mut impl Sink, name: &str, sent: bool) -> Result<(), String> {
        let list = if sent { &self.sent } else { &self.received };
        let offers = PrivateMarketplaceOffers(
            list.iter()
                .map(|p| PrivateOffer {
                    target_id: if sent { p.other } else { ME },
                    owner_id: if sent { ME } else { p.other },
                    offer_id: p.offer_id,
                    status: p.status,
                    furni_id: p.kind.id,
                    item: item(false, None),
                    price: p.price,
                    time_left_minutes: if p.status == OPEN { LISTING_MINUTES - 130 } else { 0 },
                    average_price: p.price,
                })
                .collect(),
        );
        out.send(name, |w| offers.write(w))
    }

    fn buy_private(&mut self, out: &mut impl Sink, room: &mut DemoRoom, catalog: &mut DemoCatalog, id: i32) -> Result<(), String> {
        let Some(index) = self.received.iter().position(|p| p.offer_id == id && p.status == OPEN) else {
            return out.send("PrivateMarketplaceBuyOfferResult", |w| PrivateMarketplaceBuyOfferResult { result: 2, offer_id: id }.write(w));
        };
        if self.received[index].price > catalog.credits {
            return out.send("PrivateMarketplaceBuyOfferResult", |w| PrivateMarketplaceBuyOfferResult { result: 4, offer_id: id }.write(w));
        }
        let offer = self.received.remove(index);
        catalog.credits -= offer.price;
        room.receive(out, &offer.kind, false, 1)?;
        out.send("PrivateMarketplaceBuyOfferResult", |w| PrivateMarketplaceBuyOfferResult { result: 1, offer_id: id }.write(w))?;
        catalog.send_balance(out)
    }

    fn cancel_private(&mut self, out: &mut impl Sink, room: &mut DemoRoom, chosen: impl Fn(&Private) -> bool) -> Result<(), String> {
        let (cancelled, kept): (Vec<Private>, Vec<Private>) =
            std::mem::take(&mut self.sent).into_iter().partition(|p| p.status == OPEN && chosen(p));
        self.sent = kept;
        for p in &cancelled {
            room.receive(out, &p.kind, false, 1)?;
        }
        let result = CancelledOffers { offer_ids: cancelled.iter().map(|p| p.offer_id).collect(), success: !cancelled.is_empty() };
        out.send("PrivateMarketplaceCancelOffersResult", |w| result.write(w))
    }
}
