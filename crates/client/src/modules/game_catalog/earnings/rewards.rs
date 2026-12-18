use proto::messages::IncomeReward;

pub const ALL: i8 = -1;
const DUCKETS: i8 = 0;
const CREDITS: i8 = 1;

pub const CATEGORIES: [&str; 14] = [
    "tutorial",
    "dailygift",
    "achievements",
    "marketplace",
    "habboclub",
    "levelprogression",
    "roombundlesales",
    "bonusbag",
    "donation",
    "surprise",
    "snowstorm",
    "games",
    "wiredchest",
    "agency",
];

pub const WIRED_CHEST: i8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    pub credits: i32,
    pub duckets: i32,
    pub products: i32,
}

impl Totals {
    pub fn any(self) -> bool {
        self.credits > 0 || self.duckets > 0 || self.products > 0
    }
}

pub fn name(category: i8) -> Option<&'static str> {
    usize::try_from(category).ok().and_then(|i| CATEGORIES.get(i).copied())
}

pub fn totals(rewards: &[IncomeReward]) -> Vec<(i8, Totals)> {
    let mut out: Vec<(i8, Totals)> = Vec::new();
    for reward in rewards {
        let at = match out.iter().position(|(c, _)| *c == reward.category) {
            Some(at) => at,
            None => {
                out.push((reward.category, Totals::default()));
                out.len() - 1
            }
        };
        let totals = &mut out[at].1;
        match reward.kind {
            DUCKETS => totals.duckets += reward.amount,
            CREDITS => totals.credits += reward.amount,
            _ => {}
        }
        if !reward.product_code.is_empty() {
            totals.products += 1;
        }
    }
    out
}

pub fn unseen(rewards: &[IncomeReward]) -> bool {
    rewards.iter().any(|r| r.kind != DUCKETS && r.amount > 0)
}

pub fn claim_category(button: &str) -> Option<i8> {
    Some(match button {
        "dailygift_claim_button" => 1,
        "achievements_claim_button" => 2,
        "marketplace_claim_button" => 3,
        "habboclub_claim_button" => 4,
        "levelprogression_claim_button" => 5,
        "bonusbag_claim_button" => 7,
        "donation_claim_button" => 8,
        "surprise_claim_button" => 9,
        "snowstorm_claim_button" => 10,
        "games_claim_button" => 11,
        "wiredchest_claim_button" => 12,
        "agency_claim_button" => 13,
        "claim_all_btn" => ALL,
        _ => return None,
    })
}

pub fn claim_button(category: i8) -> Option<String> {
    if category == ALL {
        return Some("claim_all_btn".into());
    }
    name(category).map(|n| format!("{n}_claim_button"))
}

pub fn exceeds_soft_limit(claimed: i64, owned: i64, limit: i64) -> bool {
    claimed > 0 && claimed + owned > limit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reward(category: i8, kind: i8, amount: i32, product: &str) -> IncomeReward {
        IncomeReward { category, kind, amount, product_code: product.into() }
    }

    #[test]
    fn totals_add_up_per_category_in_order_of_appearance() {
        let rewards = [reward(2, 0, 10, ""), reward(4, 1, 7, ""), reward(2, 1, 3, ""), reward(7, 0, 0, "bag_a"), reward(2, 0, 5, "")];
        assert_eq!(
            totals(&rewards),
            vec![
                (2, Totals { credits: 3, duckets: 15, products: 0 }),
                (4, Totals { credits: 7, duckets: 0, products: 0 }),
                (7, Totals { credits: 0, duckets: 0, products: 1 }),
            ]
        );
        assert!(!Totals::default().any());
    }

    #[test]
    fn only_rewards_that_are_not_duckets_mark_the_purse() {
        assert!(!unseen(&[reward(1, 0, 40, "")]));
        assert!(!unseen(&[reward(4, 1, 0, "")]));
        assert!(unseen(&[reward(1, 0, 40, ""), reward(4, 1, 2, "")]));
    }

    #[test]
    fn claim_buttons_map_to_their_categories_and_back() {
        assert_eq!(claim_category("bonusbag_claim_button"), Some(7));
        assert_eq!(claim_category("claim_all_btn"), Some(ALL));
        assert_eq!(claim_category("tutorial_claim_button"), None);
        assert_eq!(claim_button(7).as_deref(), Some("bonusbag_claim_button"));
        assert_eq!(claim_button(ALL).as_deref(), Some("claim_all_btn"));
        assert_eq!(claim_button(14), None);
        assert_eq!(name(WIRED_CHEST), Some("wiredchest"));
    }

    #[test]
    fn soft_limit_only_asks_when_duckets_are_claimed_past_it() {
        assert!(!exceeds_soft_limit(0, 900, 100));
        assert!(!exceeds_soft_limit(50, 50, 100));
        assert!(exceeds_soft_limit(51, 50, 100));
    }
}
