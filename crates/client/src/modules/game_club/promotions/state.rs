use proto::messages::SubscriptionResponse;

use crate::session::club::{ClubLevel, Subscription};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Discount,
    Citizenship,
    Quests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Discount,
    Citizenship,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Promotions {
    discount: bool,
    citizenship: bool,
    shown: Option<Shown>,
}

impl Promotions {
    pub fn shown(self) -> Option<Shown> {
        self.shown
    }

    pub fn club_changed(&mut self, membership: &Subscription) -> Option<Offer> {
        let vip = membership.level() == ClubLevel::Vip;
        let is_new = |response, offered: bool| membership.response == response && !offered && vip;
        self.citizenship = is_new(SubscriptionResponse::CitizenshipDiscount, self.citizenship);
        self.discount = is_new(SubscriptionResponse::DiscountAvailable, self.discount);
        if self.shown != Some(Shown::Quests) || !self.citizenship {
            self.shown = None;
        }
        if self.discount {
            self.shown = Some(Shown::Discount);
            return Some(Offer::Discount);
        }
        if self.citizenship {
            self.shown.get_or_insert(Shown::Citizenship);
            return Some(Offer::Citizenship);
        }
        None
    }

    pub fn offer_expired(&mut self) {
        (self.discount, self.citizenship) = (false, false);
        if matches!(self.shown, Some(Shown::Discount | Shown::Citizenship)) {
            self.shown = None;
        }
    }

    pub fn quests_enabled(&mut self) {
        self.shown = Some(Shown::Quests);
    }

    pub fn quests_started(&mut self) {
        if self.shown == Some(Shown::Quests) {
            self.shown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn membership(response: SubscriptionResponse, vip: bool) -> Subscription {
        let mut membership = Subscription::default();
        (membership.days, membership.vip, membership.response) = (2, vip, response);
        membership
    }

    #[test]
    fn the_discount_is_offered_once_to_expiring_vips() {
        let mut p = Promotions::default();
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, false)), None);
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true)), Some(Offer::Discount));
        assert_eq!(p.shown(), Some(Shown::Discount));
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true)), None);
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn the_quests_replace_the_discount_until_the_club_changes() {
        let mut p = Promotions::default();
        p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true));
        p.quests_enabled();
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.offer_expired();
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.club_changed(&membership(SubscriptionResponse::Login, true));
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn a_new_citizenship_discount_keeps_the_quests() {
        let mut p = Promotions::default();
        p.quests_enabled();
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true)), Some(Offer::Citizenship));
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true));
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn the_citizenship_discount_is_for_vips_until_it_expires() {
        let mut p = Promotions::default();
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, false)), None);
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true)), Some(Offer::Citizenship));
        assert_eq!(p.shown(), Some(Shown::Citizenship));
        p.offer_expired();
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn one_discount_replaces_the_other() {
        let mut p = Promotions::default();
        p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true));
        p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true));
        assert_eq!(p.shown(), Some(Shown::Citizenship));
        p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true));
        assert_eq!(p.shown(), Some(Shown::Discount));
    }
}
