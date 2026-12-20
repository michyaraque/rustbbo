use proto::messages::PaidNameChangeOffer;

use super::texts::Texts;
use crate::session::wallet::Wallet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    Cooldown,
    Club,
    Funds,
    Slots,
}

impl Requirement {
    pub const ALL: [Requirement; 4] = [Self::Cooldown, Self::Club, Self::Funds, Self::Slots];

    pub fn container(self) -> &'static str {
        match self {
            Self::Cooldown => "requirement_cooldown",
            Self::Club => "requirement_club",
            Self::Funds => "requirement_funds",
            Self::Slots => "requirement_slots",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocking {
    Missing(Requirement),
    Banned,
    Loading,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirements {
    offer: Option<PaidNameChangeOffer>,
    reservations: Option<usize>,
    met: [bool; 4],
    pub blocking: Option<Blocking>,
}

impl Requirements {
    pub fn new(offer: Option<PaidNameChangeOffer>, reservations: Option<usize>, has_club: bool, wallet: &Wallet) -> Self {
        let met = match offer {
            None => [false, has_club, false, false],
            Some(o) => [
                o.days_left <= 0,
                has_club,
                (o.credits <= 0 || wallet.credits >= o.credits) && (o.currency <= 0 || wallet.points(o.activity_point_type) >= o.currency),
                o.reservation_limit <= 0 || reservations.is_some_and(|n| (n as i32) < o.reservation_limit),
            ],
        };
        let blocking = match offer {
            None => Some(Blocking::Unavailable),
            Some(o) if o.banned => Some(Blocking::Banned),
            Some(o) if reservations.is_none() && o.reservation_limit > 0 => Some(Blocking::Loading),
            Some(_) => Requirement::ALL.iter().zip(met).find(|(_, ok)| !ok).map(|(r, _)| Blocking::Missing(*r)),
        };
        Self { offer, reservations, met, blocking }
    }

    pub fn met(&self, requirement: Requirement) -> bool {
        self.met[requirement as usize]
    }

    pub fn reservation_count(&self) -> usize {
        self.reservations.unwrap_or(0)
    }

    pub fn reservation_limit(&self) -> i32 {
        self.offer.map_or(0, |o| o.reservation_limit)
    }

    fn days_left(&self, texts: &Texts) -> String {
        let days = self.offer.map_or(0, |o| o.days_left);
        if days == 1 {
            texts.or("avatareditor.name.one_day_left", "1 day left", &[])
        } else {
            let value = days.to_string();
            texts.or("avatareditor.name.days_left", &format!("{days} days left"), &[("days", &value)])
        }
    }

    pub fn notice(&self, blocking: Blocking, texts: &Texts, price: &str) -> (String, String) {
        match blocking {
            Blocking::Missing(Requirement::Cooldown) => {
                let days = self.offer.map_or(0, |o| o.days_left).to_string();
                let detail =
                    texts.or("profile.requirements.requirement02", "Wait 30 days after creating your avatar or changing your name.", &[]);
                (self.days_left(texts), replace_days(&detail, &days))
            }
            Blocking::Missing(Requirement::Club) => (
                texts.or("avatareditor.name.club_required", "Habbo Club required", &[]),
                texts.or("avatareditor.name.join_club", "You need an active Habbo Club membership to change your name.", &[]),
            ),
            Blocking::Missing(Requirement::Funds) => (
                texts.or("avatareditor.name.insufficient_balance", "Insufficient balance", &[]),
                texts.or("avatareditor.name.required_price", &format!("Changing your name costs {price}."), &[("price", price)]),
            ),
            Blocking::Missing(Requirement::Slots) => (
                texts.or("avatareditor.name.slots_full", "Reserved names full", &[]),
                texts.or("avatareditor.name.reserved_limit", "Release a reserved name before changing your username.", &[]),
            ),
            Blocking::Banned => (
                texts.or("avatareditor.name.change_restricted", "Name change restricted", &[]),
                texts.or("profile.namechange.notification.banned", "You are banned from changing your name.", &[]),
            ),
            Blocking::Unavailable | Blocking::Loading => (
                texts.or("avatareditor.name.change_unavailable", "Name change unavailable", &[]),
                texts.or("avatareditor.name.unavailable", "Username changes are unavailable.", &[]),
            ),
        }
    }

    pub fn label(&self, requirement: Requirement, texts: &Texts) -> Option<String> {
        match requirement {
            Requirement::Club => Some(texts.or("profile.requirements.requirement01", "Active Habbo Club membership", &[])),
            Requirement::Cooldown => Some(texts.or("avatareditor.name.wait_complete", "30-day waiting period complete", &[])),
            Requirement::Slots => {
                let count = self.reservations.map_or_else(|| "null".to_string(), |n| n.to_string());
                let limit = self.reservation_limit().to_string();
                Some(texts.or(
                    "avatareditor.name.slots_used",
                    &format!("{count} of {limit} reserved name slots used"),
                    &[("count", &count), ("limit", &limit)],
                ))
            }
            Requirement::Funds => None,
        }
    }
}

fn replace_days(text: &str, days: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.to_ascii_lowercase().find("[x]") {
        out.push_str(&rest[..at]);
        out.push_str(days);
        rest = &rest[at + 3..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFER: PaidNameChangeOffer =
        PaidNameChangeOffer { days_left: 0, reservation_limit: 2, credits: 10, currency: 5, activity_point_type: 5, banned: false };

    fn wallet(credits: i32, diamonds: i32) -> Wallet {
        let mut w = Wallet::default();
        w.credits = credits;
        w.set_points(5, diamonds);
        w
    }

    #[test]
    fn the_first_unmet_requirement_blocks_in_reference_order() {
        let rich = wallet(50, 50);
        assert_eq!(Requirements::new(Some(OFFER), Some(0), true, &rich).blocking, None);
        let cooling = PaidNameChangeOffer { days_left: 3, ..OFFER };
        assert_eq!(Requirements::new(Some(cooling), Some(0), false, &rich).blocking, Some(Blocking::Missing(Requirement::Cooldown)));
        assert_eq!(Requirements::new(Some(OFFER), Some(0), true, &wallet(9, 50)).blocking, Some(Blocking::Missing(Requirement::Funds)));
        assert_eq!(Requirements::new(Some(OFFER), Some(2), true, &rich).blocking, Some(Blocking::Missing(Requirement::Slots)));
    }

    #[test]
    fn loading_bans_and_missing_offers_take_precedence() {
        let rich = wallet(50, 50);
        assert_eq!(Requirements::new(None, Some(0), true, &rich).blocking, Some(Blocking::Unavailable));
        assert_eq!(Requirements::new(Some(OFFER), None, true, &rich).blocking, Some(Blocking::Loading));
        let banned = PaidNameChangeOffer { banned: true, ..OFFER };
        assert_eq!(Requirements::new(Some(banned), None, true, &rich).blocking, Some(Blocking::Banned));
        let unlimited = PaidNameChangeOffer { reservation_limit: 0, ..OFFER };
        assert_eq!(Requirements::new(Some(unlimited), None, true, &rich).blocking, None);
    }

    #[test]
    fn day_placeholders_are_replaced_without_case() {
        assert_eq!(replace_days("Wait [x] days, [X] left", "4"), "Wait 4 days, 4 left");
    }
}
