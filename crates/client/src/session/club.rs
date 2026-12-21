use proto::messages::{SubscriptionInfo, SubscriptionResponse};

use crate::host::Event;

pub const PRODUCT: &str = "habbo_club";
pub const CENTER_LINK: &str = "habboUI/open/hccenter";
pub const BUY_PAGE: &str = "hc_membership";
pub const GIFTS_PAGE: &str = "club_gifts";
pub const EXTENSION_PROMOTION: &str = "club.membership.extend.vip.promotion.enabled";
const PRODUCT_ALIAS: &str = "club_habbo";
const DAYS_PER_PERIOD: i32 = 31;
const SECONDS_PER_MINUTE: f64 = 60.0;

pub fn open_center() -> Event {
    Event::ClientLink(CENTER_LINK.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClubLevel {
    None,
    Club,
    Vip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClubStatus {
    Active,
    Expired,
    None,
}

impl ClubStatus {
    pub fn key(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Expired => "expired",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Subscription {
    pub days: i32,
    pub periods: i32,
    pub vip: bool,
    pub past_club_days: i32,
    pub past_vip_days: i32,
    pub response: SubscriptionResponse,
    minutes: i32,
    updated_at: f64,
}

impl Subscription {
    fn new(info: &SubscriptionInfo, now: f64) -> Self {
        Self {
            days: info.days_to_period_end,
            periods: info.periods_ahead,
            vip: info.vip,
            past_club_days: info.past_club_days,
            past_vip_days: info.past_vip_days,
            response: info.response,
            minutes: info.minutes_until_expiration,
            updated_at: now,
        }
    }

    pub fn days_left(&self) -> i32 {
        self.periods.saturating_mul(DAYS_PER_PERIOD).saturating_add(self.days)
    }

    pub fn level(&self) -> ClubLevel {
        match (self.days > 0 || self.periods > 0, self.vip) {
            (false, _) => ClubLevel::None,
            (true, false) => ClubLevel::Club,
            (true, true) => ClubLevel::Vip,
        }
    }

    pub fn past_days(&self) -> i32 {
        self.past_club_days.saturating_add(self.past_vip_days)
    }

    pub fn status(&self) -> ClubStatus {
        if self.days > 0 {
            ClubStatus::Active
        } else if self.past_club_days > 0 || self.past_vip_days > 0 {
            ClubStatus::Expired
        } else {
            ClubStatus::None
        }
    }

    pub fn minutes_until_expiration(&self, now: f64) -> i32 {
        let elapsed = ((now - self.updated_at) / SECONDS_PER_MINUTE).floor() as i32;
        self.minutes.saturating_sub(elapsed).max(0)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Club {
    pub purse: Subscription,
    pub membership: Subscription,
}

impl Club {
    pub fn update(&mut self, info: &SubscriptionInfo, now: f64) -> bool {
        self.purse = Subscription::new(info, now);
        let own = matches!(info.product.as_str(), PRODUCT | PRODUCT_ALIAS);
        if own {
            self.membership =
                Subscription { days: info.days_to_period_end.max(0), periods: info.periods_ahead.max(0), ..self.purse.clone() };
        }
        own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(days: i32, periods: i32, vip: bool) -> SubscriptionInfo {
        SubscriptionInfo {
            product: PRODUCT.into(),
            days_to_period_end: days,
            periods_ahead: periods,
            vip,
            minutes_until_expiration: 90,
            ..SubscriptionInfo::default()
        }
    }

    #[test]
    fn levels_need_time_left() {
        let level = |days, periods, vip| Subscription::new(&info(days, periods, vip), 0.0).level();
        assert_eq!(level(0, 0, true), ClubLevel::None);
        assert_eq!(level(0, 2, false), ClubLevel::Club);
        assert_eq!(level(3, 0, true), ClubLevel::Vip);
        assert_eq!(Subscription::new(&info(5, 2, true), 0.0).days_left(), 67);
    }

    #[test]
    fn past_members_are_expired() {
        let mut past = Subscription::new(&info(0, 0, false), 0.0);
        assert_eq!(past.status(), ClubStatus::None);
        past.past_vip_days = 1;
        assert_eq!(past.status(), ClubStatus::Expired);
        past.days = 1;
        assert_eq!(past.status(), ClubStatus::Active);
    }

    #[test]
    fn the_remaining_minutes_run_down_to_zero() {
        let s = Subscription::new(&info(1, 0, true), 100.0);
        assert_eq!(s.minutes_until_expiration(100.0 + 119.0), 89);
        assert_eq!(s.minutes_until_expiration(100.0 + 90.0 * 60.0 + 1.0), 0);
    }

    #[test]
    fn other_products_only_reach_the_purse() {
        let mut club = Club::default();
        assert!(!club.update(&SubscriptionInfo { product: "test_other".into(), ..info(4, 0, true) }, 0.0));
        assert_eq!((club.purse.days, club.membership.days), (4, 0));
        assert!(club.update(&info(-2, 1, true), 0.0));
        assert_eq!((club.purse.days, club.membership.days), (-2, 0));
    }
}
