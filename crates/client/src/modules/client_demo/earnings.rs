use proto::messages::{IncomeReward, IncomeRewardClaim, IncomeRewardClaimResponse, IncomeRewardStatus};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 2] = ["IncomeRewardStatus", "IncomeRewardClaim"];
const ALL: i8 = -1;

pub struct DemoEarnings {
    rewards: Vec<IncomeReward>,
}

fn reward(category: i8, kind: i8, amount: i32, product_code: &str) -> IncomeReward {
    IncomeReward { category, kind, amount, product_code: product_code.into() }
}

impl Default for DemoEarnings {
    fn default() -> Self {
        Self {
            rewards: vec![
                reward(1, 0, 15, ""),
                reward(2, 0, 40, ""),
                reward(2, 1, 5, ""),
                reward(4, 1, 25, ""),
                reward(7, 0, 0, "demo_bonus_bag"),
                reward(7, 0, 0, "demo_bonus_bag"),
                reward(12, 1, 3, ""),
            ],
        }
    }
}

impl DemoEarnings {
    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "IncomeRewardStatus" => {
                let status = IncomeRewardStatus(self.rewards.clone());
                out.send("IncomeRewardStatus", |w| status.write(w))
            }
            "IncomeRewardClaim" => {
                let Ok(IncomeRewardClaim { category }) = IncomeRewardClaim::parse(r) else { return Ok(()) };
                let before = self.rewards.len();
                self.rewards.retain(|reward| category != ALL && reward.category != category);
                let response = IncomeRewardClaimResponse { category, result: self.rewards.len() < before };
                out.send("IncomeRewardClaimResponse", |w| response.write(w))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::wire::Writer;

    #[derive(Default)]
    struct Capture(Vec<(String, Vec<u8>)>);

    impl Sink for Capture {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut buf = Vec::new();
            let mut w = Writer::begin(&mut buf, 0);
            body(&mut w);
            w.finish();
            self.0.push((name.to_string(), buf[6..].to_vec()));
            Ok(())
        }
    }

    fn claim(earnings: &mut DemoEarnings, category: i8) -> IncomeRewardClaimResponse {
        let mut out = Capture::default();
        earnings.handle(&mut out, "IncomeRewardClaim", &mut Reader::new(&[category as u8])).unwrap();
        IncomeRewardClaimResponse::parse(&mut Reader::new(&out.0[0].1)).unwrap()
    }

    #[test]
    fn claims_remove_their_category_once() {
        let mut earnings = DemoEarnings::default();
        assert_eq!(claim(&mut earnings, 2), IncomeRewardClaimResponse { category: 2, result: true });
        assert!(earnings.rewards.iter().all(|r| r.category != 2));
        assert_eq!(claim(&mut earnings, 2), IncomeRewardClaimResponse { category: 2, result: false });
        assert_eq!(claim(&mut earnings, ALL), IncomeRewardClaimResponse { category: ALL, result: true });
        assert!(earnings.rewards.is_empty());
    }
}
