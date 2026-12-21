use crate::messages::users::empty_message;
use crate::messages::{CatalogOffer, CatalogProduct, Outgoing};
use crate::wire::{Reader, WireResult, Writer};

empty_message!(GetClubGift, GetClubExtendOffer, ScrGetKickbackInfo);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrGetUserInfo {
    pub product: String,
}

impl Outgoing for ScrGetUserInfo {
    const NAME: &'static str = "ScrGetUserInfo";

    fn write(&self, w: &mut Writer) {
        w.str(&self.product);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClubOfferSource {
    BuyClubPage,
    BuyVipPage,
    QuickBuyDialog,
    LoyaltyPage,
}

impl ClubOfferSource {
    pub fn code(self) -> i32 {
        match self {
            Self::BuyClubPage => 0,
            Self::BuyVipPage => 1,
            Self::QuickBuyDialog => 3,
            Self::LoyaltyPage => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetClubOffers {
    pub source: ClubOfferSource,
}

impl Outgoing for GetClubOffers {
    const NAME: &'static str = "GetClubOffers";

    fn write(&self, w: &mut Writer) {
        w.int(self.source.code());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectClubGift {
    pub product_code: String,
}

impl Outgoing for SelectClubGift {
    const NAME: &'static str = "SelectClubGift";

    fn write(&self, w: &mut Writer) {
        w.str(&self.product_code);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurchaseVipMembershipExtension {
    pub offer_id: i32,
}

impl Outgoing for PurchaseVipMembershipExtension {
    const NAME: &'static str = "PurchaseVipMembershipExtension";

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurchaseBasicMembershipExtension {
    pub offer_id: i32,
}

impl Outgoing for PurchaseBasicMembershipExtension {
    const NAME: &'static str = "PurchaseBasicMembershipExtension";

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartCampaign {
    pub campaign: String,
}

impl Outgoing for StartCampaign {
    const NAME: &'static str = "StartCampaign";

    fn write(&self, w: &mut Writer) {
        w.str(&self.campaign);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubscriptionResponse {
    #[default]
    Login,
    Purchase,
    DiscountAvailable,
    CitizenshipDiscount,
    Other(i32),
}

impl SubscriptionResponse {
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Login,
            2 => Self::Purchase,
            3 => Self::DiscountAvailable,
            4 => Self::CitizenshipDiscount,
            other => Self::Other(other),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::Login => 1,
            Self::Purchase => 2,
            Self::DiscountAvailable => 3,
            Self::CitizenshipDiscount => 4,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubscriptionInfo {
    pub product: String,
    pub days_to_period_end: i32,
    pub member_periods: i32,
    pub periods_ahead: i32,
    pub response: SubscriptionResponse,
    pub ever_member: bool,
    pub vip: bool,
    pub past_club_days: i32,
    pub past_vip_days: i32,
    pub minutes_until_expiration: i32,
    pub minutes_since_last_modified: Option<i32>,
}

impl SubscriptionInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            product: r.string()?,
            days_to_period_end: r.int()?,
            member_periods: r.int()?,
            periods_ahead: r.int()?,
            response: SubscriptionResponse::from_code(r.int()?),
            ever_member: r.bool()?,
            vip: r.bool()?,
            past_club_days: r.int()?,
            past_vip_days: r.int()?,
            minutes_until_expiration: r.int()?,
            minutes_since_last_modified: if r.remaining() > 0 { Some(r.int()?) } else { None },
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.product).int(self.days_to_period_end).int(self.member_periods).int(self.periods_ahead);
        w.int(self.response.code()).bool(self.ever_member).bool(self.vip);
        w.int(self.past_club_days).int(self.past_vip_days).int(self.minutes_until_expiration);
        if let Some(minutes) = self.minutes_since_last_modified {
            w.int(minutes);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct KickbackInfo {
    pub current_streak: i32,
    pub first_subscription_date: String,
    pub kickback_percentage: f64,
    pub total_credits_missed: i32,
    pub total_credits_rewarded: i32,
    pub total_credits_spent: i32,
    pub streak_bonus: i32,
    pub monthly_reward: i32,
    pub minutes_until_payday: i32,
}

impl KickbackInfo {
    pub fn reward(&self) -> i32 {
        self.monthly_reward.saturating_add(self.streak_bonus)
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            current_streak: r.int()?,
            first_subscription_date: r.string()?,
            kickback_percentage: r.double()?,
            total_credits_missed: r.int()?,
            total_credits_rewarded: r.int()?,
            total_credits_spent: r.int()?,
            streak_bonus: r.int()?,
            monthly_reward: r.int()?,
            minutes_until_payday: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.current_streak).str(&self.first_subscription_date).double(self.kickback_percentage);
        w.int(self.total_credits_missed).int(self.total_credits_rewarded).int(self.total_credits_spent);
        w.int(self.streak_bonus).int(self.monthly_reward).int(self.minutes_until_payday);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubOffer {
    pub id: i32,
    pub product_code: String,
    pub credits: i32,
    pub points: i32,
    pub points_type: i32,
    pub vip: bool,
    pub months: i32,
    pub extra_days: i32,
    pub giftable: bool,
    pub days_left_after_purchase: i32,
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

impl ClubOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, product_code) = (r.int()?, r.string()?);
        r.bool()?;
        Ok(Self {
            id,
            product_code,
            credits: r.int()?,
            points: r.int()?,
            points_type: r.int()?,
            vip: r.bool()?,
            months: r.int()?,
            extra_days: r.int()?,
            giftable: r.bool()?,
            days_left_after_purchase: r.int()?,
            year: r.int()?,
            month: r.int()?,
            day: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.product_code).bool(false);
        w.int(self.credits).int(self.points).int(self.points_type).bool(self.vip);
        w.int(self.months).int(self.extra_days).bool(self.giftable).int(self.days_left_after_purchase);
        w.int(self.year).int(self.month).int(self.day);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubOffers {
    pub offers: Vec<ClubOffer>,
    pub source: i32,
}

impl ClubOffers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let offers = (0..r.int()?.max(0)).map(|_| ClubOffer::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { offers, source: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.offers.len() as i32);
        for offer in &self.offers {
            offer.write(w);
        }
        w.int(self.source);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubExtendOffer {
    pub offer: ClubOffer,
    pub monthly_credits: i32,
    pub monthly_points: i32,
    pub monthly_points_type: i32,
    pub subscription_days_left: i32,
}

impl ClubExtendOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            offer: ClubOffer::parse(r)?,
            monthly_credits: r.int()?,
            monthly_points: r.int()?,
            monthly_points_type: r.int()?,
            subscription_days_left: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        self.offer.write(w);
        w.int(self.monthly_credits).int(self.monthly_points).int(self.monthly_points_type).int(self.subscription_days_left);
    }

    pub fn original_credits(&self) -> i32 {
        self.monthly_credits.saturating_mul(self.offer.months)
    }

    pub fn original_points(&self) -> i32 {
        self.monthly_points.saturating_mul(self.offer.months)
    }

    pub fn saved_credits(&self) -> i32 {
        self.original_credits().saturating_sub(self.offer.credits)
    }

    pub fn saved_points(&self) -> i32 {
        self.original_points().saturating_mul(self.offer.months).saturating_sub(self.offer.points)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClubGiftTerms {
    pub offer_id: i32,
    pub vip: bool,
    pub days_required: i32,
    pub selectable: bool,
}

impl ClubGiftTerms {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { offer_id: r.int()?, vip: r.bool()?, days_required: r.int()?, selectable: r.bool()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).bool(self.vip).int(self.days_required).bool(self.selectable);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClubGiftInfo {
    pub days_until_next: i32,
    pub available: i32,
    pub offers: Vec<CatalogOffer>,
    pub terms: Vec<ClubGiftTerms>,
}

impl ClubGiftInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (days_until_next, available) = (r.int()?, r.int()?);
        let offers = (0..r.int()?.max(0)).map(|_| CatalogOffer::parse(r)).collect::<WireResult<_>>()?;
        let terms = (0..r.int()?.max(0)).map(|_| ClubGiftTerms::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { days_until_next, available, offers, terms })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.days_until_next).int(self.available).int(self.offers.len() as i32);
        for offer in &self.offers {
            offer.write(w);
        }
        w.int(self.terms.len() as i32);
        for terms in &self.terms {
            terms.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubGiftSelected {
    pub product_code: String,
    pub products: Vec<CatalogProduct>,
}

impl ClubGiftSelected {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let product_code = r.string()?;
        let products = (0..r.int()?.max(0)).map(|_| CatalogProduct::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { product_code, products })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.product_code).int(self.products.len() as i32);
        for product in &self.products {
            product.write(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn offer(months: i32) -> ClubOffer {
        ClubOffer {
            id: 11,
            product_code: "TEST_CLUB_3".into(),
            credits: 60,
            points: 5,
            points_type: 5,
            vip: true,
            months,
            extra_days: 2,
            giftable: true,
            days_left_after_purchase: 95,
            year: 2031,
            month: 4,
            day: 9,
        }
    }

    fn product() -> CatalogProduct {
        CatalogProduct { kind: "s".into(), class_id: 230, extra: String::new(), count: 1, limited: None }
    }

    #[test]
    fn subscription_info_round_trips_with_and_without_its_last_field() {
        let full = SubscriptionInfo {
            product: "test_club".into(),
            days_to_period_end: 12,
            member_periods: 4,
            periods_ahead: 1,
            response: SubscriptionResponse::DiscountAvailable,
            ever_member: true,
            vip: true,
            past_club_days: 40,
            past_vip_days: 9,
            minutes_until_expiration: 600,
            minutes_since_last_modified: Some(3),
        };
        for info in [SubscriptionInfo { minutes_since_last_modified: None, ..full.clone() }, full] {
            assert_eq!(SubscriptionInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap(), info);
        }
    }

    #[test]
    fn response_codes_round_trip() {
        for code in 0..7 {
            assert_eq!(SubscriptionResponse::from_code(code).code(), code);
        }
        assert_eq!(SubscriptionResponse::from_code(4), SubscriptionResponse::CitizenshipDiscount);
    }

    #[test]
    fn kickback_info_round_trips() {
        let info = KickbackInfo {
            current_streak: 33,
            first_subscription_date: "1-1-2030".into(),
            kickback_percentage: 0.1,
            total_credits_missed: 1,
            total_credits_rewarded: 2,
            total_credits_spent: 150,
            streak_bonus: 5,
            monthly_reward: 15,
            minutes_until_payday: 4000,
        };
        assert_eq!(KickbackInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap(), info);
    }

    #[test]
    fn offers_round_trip() {
        let offers = ClubOffers { offers: vec![offer(1), offer(3)], source: 1 };
        assert_eq!(ClubOffers::parse(&mut Reader::new(&body(|w| offers.write(w)))).unwrap(), offers);
    }

    #[test]
    fn an_extension_offer_compares_with_the_monthly_price() {
        let extension =
            ClubExtendOffer { offer: offer(3), monthly_credits: 25, monthly_points: 2, monthly_points_type: 5, subscription_days_left: 4 };
        assert_eq!(ClubExtendOffer::parse(&mut Reader::new(&body(|w| extension.write(w)))).unwrap(), extension);
        assert_eq!((extension.original_credits(), extension.original_points()), (75, 6));
        assert_eq!((extension.saved_credits(), extension.saved_points()), (15, 13));
    }

    #[test]
    fn gift_messages_round_trip() {
        let gift = CatalogOffer {
            id: 7,
            localization: "test_gift".into(),
            rent: false,
            credits: 0,
            points: 0,
            points_type: 0,
            silver: 0,
            giftable: false,
            products: vec![product()],
            club_level: 0,
            bundle_allowed: false,
            preview_image: String::new(),
        };
        let info = ClubGiftInfo {
            days_until_next: 8,
            available: 2,
            offers: vec![gift],
            terms: vec![ClubGiftTerms { offer_id: 7, vip: true, days_required: 62, selectable: false }],
        };
        assert_eq!(ClubGiftInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap(), info);
        let selected = ClubGiftSelected { product_code: "test_gift".into(), products: vec![product()] };
        assert_eq!(ClubGiftSelected::parse(&mut Reader::new(&body(|w| selected.write(w)))).unwrap(), selected);
    }

    #[test]
    fn requests_carry_their_only_value() {
        let written = body(|w| GetClubOffers { source: ClubOfferSource::LoyaltyPage }.write(w));
        assert_eq!(Reader::new(&written).int().unwrap(), 6);
        let written = body(|w| SelectClubGift { product_code: "test_gift".into() }.write(w));
        assert_eq!(Reader::new(&written).string().unwrap(), "test_gift");
        let written = body(|w| PurchaseVipMembershipExtension { offer_id: 4 }.write(w));
        assert_eq!(Reader::new(&written).int().unwrap(), 4);
    }
}
