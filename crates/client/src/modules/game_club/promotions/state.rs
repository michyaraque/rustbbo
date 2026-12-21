use proto::messages::SubscriptionResponse;

use crate::session::club::{ClubLevel, Subscription};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Discount,
    Quests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Kept,
    Created,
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

    pub fn club_changed(&mut self, membership: &Subscription) -> Change {
        let vip = membership.level() == ClubLevel::Vip;
        self.citizenship = membership.response == SubscriptionResponse::CitizenshipDiscount && !self.citizenship && vip;
        if !self.citizenship && self.shown == Some(Shown::Quests) {
            self.shown = None;
        }
        self.discount = membership.response == SubscriptionResponse::DiscountAvailable && !self.discount && vip;
        if self.discount {
            self.shown = Some(Shown::Discount);
            return Change::Created;
        }
        if self.shown == Some(Shown::Discount) {
            self.shown = None;
        }
        Change::Kept
    }

    pub fn discount_expired(&mut self) {
        self.discount = false;
        if self.shown == Some(Shown::Discount) {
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
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, false)), Change::Kept);
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true)), Change::Created);
        assert_eq!(p.shown(), Some(Shown::Discount));
        assert_eq!(p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true)), Change::Kept);
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn the_quests_replace_the_discount_until_the_club_changes() {
        let mut p = Promotions::default();
        p.club_changed(&membership(SubscriptionResponse::DiscountAvailable, true));
        p.quests_enabled();
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.discount_expired();
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.club_changed(&membership(SubscriptionResponse::Login, true));
        assert_eq!(p.shown(), None);
    }

    #[test]
    fn a_new_citizenship_discount_keeps_the_quests() {
        let mut p = Promotions::default();
        p.quests_enabled();
        p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true));
        assert_eq!(p.shown(), Some(Shown::Quests));
        p.club_changed(&membership(SubscriptionResponse::CitizenshipDiscount, true));
        assert_eq!(p.shown(), None);
    }
}
