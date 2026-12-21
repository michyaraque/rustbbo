use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentTimingCode {
    pub scheduling: String,
    pub code: String,
}

impl CurrentTimingCode {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { scheduling: r.string()?, code: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCurrentTimingCode(pub String);

impl Outgoing for GetCurrentTimingCode {
    const NAME: &'static str = "GetCurrentTimingCode";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecondsUntil {
    pub time: String,
    pub seconds: i32,
}

impl SecondsUntil {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { time: r.string()?, seconds: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetSecondsUntil(pub String);

impl Outgoing for GetSecondsUntil {
    const NAME: &'static str = "GetSecondsUntil";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BonusRareInfo {
    pub product_code: String,
    pub class_id: i32,
    pub total_coins: i32,
    pub coins_still_required: i32,
}

impl BonusRareInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { product_code: r.string()?, class_id: r.int()?, total_coins: r.int()?, coins_still_required: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetBonusRareInfo;

impl Outgoing for GetBonusRareInfo {
    const NAME: &'static str = "GetBonusRareInfo";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardToRandomPromotedRoom(pub String);

impl Outgoing for ForwardToRandomPromotedRoom {
    const NAME: &'static str = "ForwardToARandomPromotedRoom";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestBadge(pub String);

impl Outgoing for RequestBadge {
    const NAME: &'static str = "RequestABadge";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_code_reads_scheduling_then_code() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("2001-01-01 00:00,first").str("first");
        w.finish();
        let parsed = CurrentTimingCode::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(parsed, CurrentTimingCode { scheduling: "2001-01-01 00:00,first".into(), code: "first".into() });
    }

    #[test]
    fn seconds_until_reads_the_time_then_the_seconds() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("2001-01-01 00:00").int(90);
        w.finish();
        let parsed = SecondsUntil::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(parsed, SecondsUntil { time: "2001-01-01 00:00".into(), seconds: 90 });
    }

    #[test]
    fn bonus_rare_info_reads_the_product_and_both_amounts() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("lamp").int(7).int(120).int(20);
        w.finish();
        let parsed = BonusRareInfo::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(parsed, BonusRareInfo { product_code: "lamp".into(), class_id: 7, total_coins: 120, coins_still_required: 20 });
    }
}
