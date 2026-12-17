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
}
