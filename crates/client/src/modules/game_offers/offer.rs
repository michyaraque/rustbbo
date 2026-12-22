use crate::content::localization::Params;
use proto::messages::TargetedOfferData;

use crate::session::wallet::Wallet;

const EXPIRATION_MARGIN_SECONDS: f64 = 10.0;
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: f64 = 24.0 * HOUR as f64;
const MONTH: f64 = 30.0 * DAY;
const YEAR: f64 = 365.0 * DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackingState {
    OfferOpened = 1,
    Minimized = 4,
}

impl TrackingState {
    pub const MINIMIZED: i32 = TrackingState::Minimized as i32;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub data: TargetedOfferData,
    pub expires_at: f64,
}

impl Offer {
    pub fn new(data: TargetedOfferData, now: f64) -> Self {
        let expires_at = if data.seconds_to_expiration > 0 { data.seconds_to_expiration as f64 + now } else { 0.0 };
        Self { data, expires_at }
    }

    pub fn has_expiration(&self) -> bool {
        self.expires_at != 0.0
    }

    pub fn seconds_remaining(&self, now: f64) -> i64 {
        ((self.expires_at - now - EXPIRATION_MARGIN_SECONDS).floor() as i64).max(0)
    }

    pub fn is_expired(&self, now: f64) -> bool {
        self.has_expiration() && self.seconds_remaining(now) <= 0
    }

    pub fn affordable(&self, wallet: &Wallet, quantity: i32) -> bool {
        wallet.credits >= self.data.price_in_credits * quantity
            && wallet.points(self.data.activity_point_type) >= self.data.price_in_activity_points * quantity
    }

    pub fn quantity_valid(&self, quantity: i32) -> bool {
        quantity >= 1 && quantity <= self.data.purchase_limit
    }

    pub fn purchased(&mut self, quantity: i32) {
        self.data.purchase_limit -= quantity;
    }
}

fn friendly_key(seconds: f64) -> (&'static str, i64) {
    let (unit, size) = if seconds > YEAR {
        ("friendlytime.years", YEAR)
    } else if seconds > MONTH {
        ("friendlytime.months", MONTH)
    } else if seconds > DAY {
        ("friendlytime.days", DAY)
    } else if seconds > HOUR as f64 {
        ("friendlytime.hours", HOUR as f64)
    } else if seconds > MINUTE as f64 {
        ("friendlytime.minutes", MINUTE as f64)
    } else {
        ("friendlytime.seconds", 1.0)
    };
    (unit, (seconds / size).round() as i64)
}

pub fn clock(seconds: i64) -> String {
    let hours = seconds / HOUR;
    let minutes = (seconds - hours * HOUR) / MINUTE;
    let rest = seconds - hours * HOUR - minutes * MINUTE;
    let mut text = if hours > 0 { format!("{hours}:") } else { String::new() };
    text.push_str(&format!("{minutes:02}"));
    if hours == 0 {
        text.push_str(&format!(":{rest:02}"));
    }
    text
}

pub fn time_left(seconds: i64, text: impl Fn(&str) -> Option<String>) -> String {
    let hours = seconds / HOUR;
    let localized = |key: &str, amount: i64| text(key).unwrap_or_else(|| key.to_string()).fill_param("amount", &amount.to_string());
    if hours > 24 {
        let (key, amount) = friendly_key(seconds as f64);
        localized(key, amount)
    } else if hours > 0 {
        localized("friendlytime.hours.short", hours)
    } else {
        clock(seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(seconds: i32, limit: i32) -> TargetedOfferData {
        TargetedOfferData {
            seconds_to_expiration: seconds,
            purchase_limit: limit,
            price_in_credits: 5,
            price_in_activity_points: 2,
            activity_point_type: 5,
            ..TargetedOfferData::default()
        }
    }

    #[test]
    fn remaining_time_keeps_the_reference_margin() {
        let offer = Offer::new(data(100, 1), 50.0);
        assert_eq!(offer.seconds_remaining(50.0), 90);
        assert!(!offer.is_expired(139.0));
        assert!(offer.is_expired(141.0));
        let open = Offer::new(data(0, 1), 50.0);
        assert!(!open.has_expiration() && !open.is_expired(1000.0));
        assert_eq!(open.seconds_remaining(1000.0), 0);
    }

    #[test]
    fn balance_and_quantity_follow_the_offer() {
        let mut wallet = Wallet::default();
        wallet.credits = 10;
        wallet.set_points(5, 3);
        let mut offer = Offer::new(data(0, 3), 0.0);
        assert!(offer.affordable(&wallet, 1));
        assert!(!offer.affordable(&wallet, 2));
        assert!(offer.quantity_valid(3) && !offer.quantity_valid(4) && !offer.quantity_valid(0));
        offer.purchased(2);
        assert_eq!(offer.data.purchase_limit, 1);
    }

    #[test]
    fn time_left_formats_like_the_offer_formatter() {
        let text = |k: &str| Some(format!("{k}=%amount%"));
        assert_eq!(time_left(65, text), "01:05");
        assert_eq!(time_left(2 * 3600 + 5, text), "friendlytime.hours.short=2");
        assert_eq!(time_left(3 * 86400, text), "friendlytime.days=3");
        assert_eq!(clock(3 * 3600 + 120), "3:02");
    }
}
