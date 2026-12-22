use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetMySanctionStatus;

impl Outgoing for GetMySanctionStatus {
    const NAME: &'static str = "GetMySanctionStatus";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetCfhMyReportStatus;

impl Outgoing for GetCfhMyReportStatus {
    const NAME: &'static str = "GetCfhMyReportStatus";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppealCfh {
    pub report_id: i64,
}

impl Outgoing for AppealCfh {
    const NAME: &'static str = "AppealCfh";
    fn write(&self, w: &mut Writer) {
        w.int(self.report_id as i32);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SanctionKind {
    pub name: String,
    pub hours: i32,
    pub probation_days: i32,
}

impl SanctionKind {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { name: r.string()?, hours: r.int()?, probation_days: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.name).int(self.hours).int(self.probation_days);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sanction {
    pub current: SanctionKind,
    pub description: String,
    pub gradual: bool,
    pub probation_hours_left: i32,
    pub next: SanctionKind,
}

impl Sanction {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            current: SanctionKind::parse(r)?,
            description: r.string()?,
            gradual: r.bool()?,
            probation_hours_left: r.int()?,
            next: SanctionKind::parse(r)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        self.current.write(w);
        w.str(&self.description).bool(self.gradual).int(self.probation_hours_left);
        self.next.write(w);
    }
}

pub fn parse_sanctions(r: &mut Reader) -> WireResult<Vec<Sanction>> {
    (0..r.int()?.max(0)).map(|_| Sanction::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appeal {
    None,
    Pending,
    Action,
    NoAction,
}

impl Appeal {
    pub fn from_wire(status: i8) -> Self {
        match status {
            0 => Self::None,
            2 => Self::Action,
            3 => Self::NoAction,
            _ => Self::Pending,
        }
    }

    pub fn wire(self) -> i8 {
        match self {
            Self::None => 0,
            Self::Pending => 1,
            Self::Action => 2,
            Self::NoAction => 3,
        }
    }
}

const UNRESOLVED: i64 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfhReport {
    pub id: i64,
    pub created_ms: i64,
    pub message: String,
    pub topic: i32,
    pub account: String,
    pub closed_ms: Option<i64>,
    pub sanctioned: bool,
    pub automatic: bool,
    pub appeal: Appeal,
    pub appealed_ms: i64,
    pub appeal_resolved_ms: Option<i64>,
}

impl CfhReport {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let moment = |ms: i64| (ms != UNRESOLVED).then_some(ms);
        Ok(Self {
            id: r.long()?,
            created_ms: r.long()?,
            message: r.string()?,
            topic: r.int()?,
            account: r.string()?,
            closed_ms: moment(r.long()?),
            sanctioned: r.bool()?,
            automatic: r.bool()?,
            appeal: Appeal::from_wire(r.byte()?),
            appealed_ms: r.long()?,
            appeal_resolved_ms: moment(r.long()?),
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.long(self.id).long(self.created_ms).str(&self.message).int(self.topic).str(&self.account);
        w.long(self.closed_ms.unwrap_or(UNRESOLVED)).bool(self.sanctioned).bool(self.automatic).byte(self.appeal.wire());
        w.long(self.appealed_ms).long(self.appeal_resolved_ms.unwrap_or(UNRESOLVED));
    }
}

pub fn parse_cfh_reports(r: &mut Reader) -> WireResult<Vec<CfhReport>> {
    (0..r.int()?.max(0)).map(|_| CfhReport::parse(r)).collect()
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
    fn an_appeal_names_its_report_with_an_integer() {
        assert_eq!(body(|w| AppealCfh { report_id: 7 }.write(w)), [0, 0, 0, 7]);
    }

    #[test]
    fn sanctions_survive_a_round_trip() {
        let sanction = Sanction {
            description: "You were muted.".into(),
            gradual: true,
            probation_hours_left: 30,
            next: SanctionKind { name: "MUTE".into(), hours: 4, probation_days: 10 },
            ..Sanction::default()
        };
        let bytes = body(|w| {
            w.int(1);
            sanction.write(w);
        });
        assert_eq!(parse_sanctions(&mut Reader::new(&bytes)).unwrap(), [sanction]);
    }

    #[test]
    fn reports_read_unresolved_moments_as_none() {
        let report = CfhReport {
            id: 7,
            created_ms: 1_000,
            message: "spam".into(),
            topic: 12,
            account: "Someone".into(),
            closed_ms: None,
            sanctioned: false,
            automatic: true,
            appeal: Appeal::Pending,
            appealed_ms: 2_000,
            appeal_resolved_ms: Some(3_000),
        };
        let bytes = body(|w| {
            w.int(1);
            report.write(w);
        });
        assert_eq!(parse_cfh_reports(&mut Reader::new(&bytes)).unwrap(), [report]);
    }
}
