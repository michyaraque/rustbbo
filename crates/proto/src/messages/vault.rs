use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeReward {
    pub category: i8,
    pub kind: i8,
    pub amount: i32,
    pub product_code: String,
}

impl IncomeReward {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { category: r.byte()?, kind: r.byte()?, amount: r.int()?, product_code: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.byte(self.category).byte(self.kind).int(self.amount).str(&self.product_code);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IncomeRewardStatus(pub Vec<IncomeReward>);

impl IncomeRewardStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self((0..r.int()?.max(0)).map(|_| IncomeReward::parse(r)).collect::<WireResult<_>>()?))
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for reward in &self.0 {
            reward.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomeRewardClaimResponse {
    pub category: i8,
    pub result: bool,
}

impl IncomeRewardClaimResponse {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { category: r.byte()?, result: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.byte(self.category).bool(self.result);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomeRewardNotification {
    pub category: i8,
}

impl IncomeRewardNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { category: r.byte()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.byte(self.category);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetIncomeRewardStatus;

impl Outgoing for GetIncomeRewardStatus {
    const NAME: &'static str = "IncomeRewardStatus";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomeRewardClaim {
    pub category: i8,
}

impl IncomeRewardClaim {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { category: r.byte()? })
    }
}

impl Outgoing for IncomeRewardClaim {
    const NAME: &'static str = "IncomeRewardClaim";
    fn write(&self, w: &mut Writer) {
        w.byte(self.category);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn status_lists_each_reward_with_its_category_type_amount_and_product() {
        let b = body(|w| {
            w.int(2).byte(1).byte(0).int(15).str("").byte(7).byte(1).int(3).str("bonus_bag_demo");
        });
        let status = IncomeRewardStatus::parse(&mut Reader::new(&b)).unwrap();
        assert_eq!(
            status.0,
            vec![
                IncomeReward { category: 1, kind: 0, amount: 15, product_code: String::new() },
                IncomeReward { category: 7, kind: 1, amount: 3, product_code: "bonus_bag_demo".into() },
            ]
        );
        assert_eq!(body(|w| status.write(w)), b);
    }

    #[test]
    fn claim_response_and_notification_read_a_signed_category() {
        let b = body(|w| {
            w.byte(-1).bool(true);
        });
        assert_eq!(
            IncomeRewardClaimResponse::parse(&mut Reader::new(&b)).unwrap(),
            IncomeRewardClaimResponse { category: -1, result: true }
        );
        let n = body(|w| {
            w.byte(12);
        });
        assert_eq!(IncomeRewardNotification::parse(&mut Reader::new(&n)).unwrap(), IncomeRewardNotification { category: 12 });
    }

    #[test]
    fn claim_writes_the_category_as_one_byte() {
        let b = body(|w| IncomeRewardClaim { category: -1 }.write(w));
        assert_eq!(b, vec![0xff]);
        assert_eq!(IncomeRewardClaim::parse(&mut Reader::new(&b)).unwrap(), IncomeRewardClaim { category: -1 });
        assert!(body(|w| GetIncomeRewardStatus.write(w)).is_empty());
    }
}
