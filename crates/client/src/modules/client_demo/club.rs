use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{
    CatalogNode, CatalogOffer, CatalogPage, CatalogProduct, ClubExtendOffer, ClubGiftInfo, ClubGiftSelected, ClubGiftTerms, ClubOffer,
    ClubOffers, KickbackInfo, SubscriptionInfo, SubscriptionResponse,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Sink};
use crate::session::club::{BUY_PAGE, GIFTS_PAGE, PRODUCT};

pub const STATUS: &str = "demo.club";
pub const HANDLED: [&str; 7] = [
    "ScrGetUserInfo",
    "ScrGetKickbackInfo",
    "GetClubOffers",
    "GetClubGift",
    "SelectClubGift",
    "GetClubExtendOffer",
    "PurchaseVipMembershipExtension",
];
const CATALOG_TYPE: &str = "NORMAL";
const ICON: i32 = 60;
const HEADER: &str = "catalog_club_headline1";
const TEASER: &str = "hc_catalog_teaser";
const DAYS_PER_PERIOD: i32 = 31;
const MINUTES_PER_DAY: i32 = 1440;
const VIP_LEVEL: i32 = 2;
const EXTENSION_OFFER: i32 = 7101;
const EXTENSION_CREDITS: i32 = 20;
const MONTHLY_CREDITS: i32 = 25;
const PAGES: [(i32, &str, &str, &str); 4] = [
    (71, BUY_PAGE, "Join the club", "vip_buy"),
    (72, "club_compare", "Compare the clubs", "club_buy"),
    (73, "club_loyalty", "Loyal members", "loyalty_vip_buy"),
    (74, GIFTS_PAGE, "Monthly gifts", "club_gifts"),
];
const OFFERS: [(i32, &str, i32, i32, bool); 4] = [
    (7001, "TEST_CLUB_1_MONTH", 25, 1, true),
    (7002, "TEST_CLUB_3_MONTHS", 60, 3, true),
    (7003, "TEST_CLUB_6_MONTHS", 105, 6, true),
    (7004, "TEST_BASIC_1_MONTH", 15, 1, false),
];
const GIFTS: [(&str, i32, bool); 5] = [
    ("club_sofa", 0, true),
    ("chair_plasto", 31, true),
    ("table_plasto_square", 62, false),
    ("throne", 400, false),
    ("hologram", 90, false),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Active,
    None,
    Expired,
    Expiring,
    Citizenship,
}

impl Status {
    fn parse(name: &str) -> Self {
        match name {
            "none" => Self::None,
            "expired" => Self::Expired,
            "expiring" => Self::Expiring,
            "citizenship" => Self::Citizenship,
            _ => Self::Active,
        }
    }

    fn days(self) -> i32 {
        match self {
            Self::Active => 12,
            Self::Expiring | Self::Citizenship => 2,
            Self::None | Self::Expired => 0,
        }
    }

    fn past_days(self) -> i32 {
        if self == Self::None { 0 } else { 70 }
    }

    fn response(self) -> SubscriptionResponse {
        match self {
            Self::Expiring => SubscriptionResponse::DiscountAvailable,
            Self::Citizenship => SubscriptionResponse::CitizenshipDiscount,
            Self::Active | Self::None | Self::Expired => SubscriptionResponse::Login,
        }
    }
}

#[derive(Clone)]
struct Gift {
    kind: FurniType,
    offer: CatalogOffer,
    terms: ClubGiftTerms,
}

#[derive(Clone)]
pub struct DemoClub {
    days: i32,
    past_days: i32,
    response: SubscriptionResponse,
    gifts: Vec<Gift>,
    available: i32,
}

fn club_offer(&(id, code, credits, months, vip): &(i32, &str, i32, i32, bool)) -> ClubOffer {
    ClubOffer {
        id,
        product_code: code.into(),
        credits,
        points: 0,
        points_type: 0,
        vip,
        months,
        extra_days: 0,
        giftable: vip && months == 1,
        days_left_after_purchase: months * DAYS_PER_PERIOD,
        year: 2031,
        month: 1 + months,
        day: 15,
    }
}

fn catalog_offer(id: i32, code: &str, credits: i32, products: Vec<CatalogProduct>) -> CatalogOffer {
    CatalogOffer {
        id,
        localization: code.into(),
        rent: false,
        credits,
        points: 0,
        points_type: 0,
        silver: 0,
        giftable: false,
        products,
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    }
}

pub fn offers() -> Vec<(i32, CatalogOffer)> {
    let sold = |page: i32| OFFERS.iter().map(move |&(id, code, credits, ..)| (page, catalog_offer(id, code, credits, Vec::new())));
    PAGES.iter().filter(|(.., layout)| *layout != "club_gifts").flat_map(|&(page, ..)| sold(page)).collect()
}

pub fn tab() -> CatalogNode {
    let node = |page_id: i32, name: &str, title: &str, children: Vec<CatalogNode>| CatalogNode {
        visible: true,
        icon: ICON,
        page_id,
        page_name: name.into(),
        localization: title.into(),
        offer_ids: Vec::new(),
        children,
    };
    let pages = PAGES.iter().map(|&(id, name, title, _)| node(id, name, title, Vec::new())).collect();
    node(-1, "club", "Club", pages)
}

pub fn pages() -> Vec<(i32, CatalogPage)> {
    let page = |id: i32, layout: &str| CatalogPage {
        page_id: id,
        catalog_type: CATALOG_TYPE.into(),
        layout: layout.into(),
        images: vec![HEADER.into(), TEASER.into()],
        texts: vec!["Everything about the club membership.".into()],
        offers: Vec::new(),
        offer_id: -1,
        season_currency_as_credits: false,
        front_page: Vec::new(),
    };
    PAGES.iter().map(|&(id, _, _, layout)| (id, page(id, layout))).collect()
}

pub fn months(offer_id: i32) -> Option<i32> {
    OFFERS.iter().find(|(id, ..)| *id == offer_id).map(|(_, _, _, months, _)| *months)
}

impl DemoClub {
    pub fn new(furnidata: &Furnidata, status: &str) -> Self {
        let status = Status::parse(status);
        let gifts = GIFTS
            .iter()
            .enumerate()
            .filter_map(|(index, &(class, days_required, selectable))| {
                let kind = furnidata.find_floor(class)?.clone();
                let offer_id = 7201 + index as i32;
                let product = CatalogProduct { kind: "s".into(), class_id: kind.id, extra: String::new(), count: 1, limited: None };
                Some(Gift {
                    offer: catalog_offer(offer_id, class, 0, vec![product]),
                    terms: ClubGiftTerms { offer_id, vip: index % 2 == 1, days_required, selectable },
                    kind,
                })
            })
            .collect();
        let days = status.days();
        Self { days, past_days: status.past_days(), response: status.response(), gifts, available: i32::from(days > 0) * 2 }
    }

    pub fn level(&self) -> i32 {
        if self.days > 0 { VIP_LEVEL } else { 0 }
    }

    pub fn send_status(&self, out: &mut impl Sink) -> Result<(), String> {
        let info = SubscriptionInfo {
            product: PRODUCT.into(),
            days_to_period_end: self.days % DAYS_PER_PERIOD,
            member_periods: 3,
            periods_ahead: self.days / DAYS_PER_PERIOD,
            response: self.response,
            ever_member: self.past_days > 0,
            vip: self.days > 0,
            past_club_days: self.past_days / 2,
            past_vip_days: self.past_days - self.past_days / 2,
            minutes_until_expiration: self.days * MINUTES_PER_DAY,
            minutes_since_last_modified: Some(5),
        };
        out.send("ScrSendUserInfo", |w| info.write(w))
    }

    pub fn extend(&mut self, out: &mut impl Sink, months: i32) -> Result<(), String> {
        self.days += months * DAYS_PER_PERIOD;
        self.response = SubscriptionResponse::Purchase;
        let level = self.level();
        out.send("UserRights", |w| {
            w.int(level).int(1).bool(false);
        })?;
        self.send_status(out)
    }

    fn send_gifts(&self, out: &mut impl Sink) -> Result<(), String> {
        let info = ClubGiftInfo {
            days_until_next: 9,
            available: self.available,
            offers: self.gifts.iter().map(|g| g.offer.clone()).collect(),
            terms: self.gifts.iter().map(|g| ClubGiftTerms { selectable: g.terms.selectable && self.days > 0, ..g.terms }).collect(),
        };
        out.send("ClubGiftInfo", |w| info.write(w))
    }

    fn send_kickback(&self, out: &mut impl Sink) -> Result<(), String> {
        let info = KickbackInfo {
            current_streak: self.past_days + self.days,
            first_subscription_date: "15-03-2030".into(),
            kickback_percentage: 0.1,
            total_credits_missed: 0,
            total_credits_rewarded: 40,
            total_credits_spent: if self.days > 0 { 157 } else { 0 },
            streak_bonus: if self.days > 0 { 5 } else { 0 },
            monthly_reward: if self.days > 0 { 15 } else { 0 },
            minutes_until_payday: 6 * MINUTES_PER_DAY,
        };
        out.send("ScrSendKickbackInfo", |w| info.write(w))
    }

    fn select_gift(&mut self, out: &mut impl Sink, room: &mut DemoRoom, code: &str) -> Result<(), String> {
        let Some(gift) = self.gifts.iter().find(|g| g.offer.localization == code).filter(|_| self.available > 0) else { return Ok(()) };
        self.available -= 1;
        room.receive(out, &gift.kind, false, 1)?;
        let selected = ClubGiftSelected { product_code: code.into(), products: gift.offer.products.clone() };
        out.send("ClubGiftSelected", |w| selected.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "ScrGetUserInfo" => self.send_status(out),
            "ScrGetKickbackInfo" => self.send_kickback(out),
            "GetClubOffers" => {
                let offers = ClubOffers { offers: OFFERS.iter().map(club_offer).collect(), source: r.int().unwrap_or(0) };
                out.send("ClubOffers", |w| offers.write(w))
            }
            "GetClubGift" => self.send_gifts(out),
            "SelectClubGift" => self.select_gift(out, room, &r.string().unwrap_or_default()),
            "GetClubExtendOffer" => {
                let offer = ClubExtendOffer {
                    offer: club_offer(&(EXTENSION_OFFER, "TEST_CLUB_EXTENSION", EXTENSION_CREDITS, 1, true)),
                    monthly_credits: MONTHLY_CREDITS,
                    monthly_points: 0,
                    monthly_points_type: 0,
                    subscription_days_left: self.days,
                };
                out.send("ClubExtendOffer", |w| offer.write(w))
            }
            "PurchaseVipMembershipExtension" => self.extend(out, 1),
            _ => Ok(()),
        }
    }
}

pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
    let notice = |code: i32| {
        move |w: &mut proto::wire::Writer| {
            w.int(code);
        }
    };
    match text.trim() {
        ":clubgift" => out.send("ClubGiftNotification", notice(1))?,
        ":hopper" => out.send("CustomUserNotification", notice(2))?,
        ":gate" => out.send("CustomUserNotification", notice(3))?,
        ":clubquests" => out.send("CitizenshipVipOfferPromoEnabled", |_| {})?,
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_buy_page_sells_the_same_offers() {
        let offers = offers();
        assert_eq!(offers.len(), 3 * OFFERS.len());
        assert!(offers.iter().all(|(_, o)| months(o.id).is_some()));
        assert_eq!(tab().children.len(), pages().len());
    }

    #[test]
    fn the_status_sets_the_level() {
        let furnidata = Furnidata::default();
        for (name, level) in [("active", 2), ("none", 0), ("expired", 0), ("expiring", 2), ("", 2)] {
            assert_eq!(DemoClub::new(&furnidata, name).level(), level, "{name}");
        }
    }
}
