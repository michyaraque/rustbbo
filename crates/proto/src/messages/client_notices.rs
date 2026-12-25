use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanInfo {
    pub target: i16,
    pub reason: String,
    pub expires_in_seconds: i32,
    pub localized_reason: String,
}

impl BanInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { target: r.short()?, reason: r.string()?, expires_in_seconds: r.int()?, localized_reason: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorReport {
    pub message_id: i32,
    pub error_code: i32,
    pub timestamp: String,
}

impl ErrorReport {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { message_id: r.int()?, error_code: r.int()?, timestamp: r.string()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientFocusGained;

impl Outgoing for ClientFocusGained {
    const NAME: &'static str = "ClientFocusGained";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientFocusLost;

impl Outgoing for ClientFocusLost {
    const NAME: &'static str = "ClientFocusLost";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetInterstitial;

impl Outgoing for GetInterstitial {
    const NAME: &'static str = "GetInterstitial";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LagWarningReport {
    pub warnings: i32,
}

impl Outgoing for LagWarningReport {
    const NAME: &'static str = "LagWarningReport";
    fn write(&self, w: &mut Writer) {
        w.int(self.warnings);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerformanceLog {
    pub running_seconds: i32,
    pub user_agent: String,
    pub flash_version: String,
    pub system: String,
    pub browser: String,
    pub is_debugger: bool,
    pub memory_kb: i32,
    pub reserved: i32,
    pub garbage_collections: i32,
    pub average_update_ms: i32,
    pub slow_updates: i32,
}

impl Outgoing for PerformanceLog {
    const NAME: &'static str = "PerformanceLog";
    fn write(&self, w: &mut Writer) {
        w.int(self.running_seconds).str(&self.user_agent).str(&self.flash_version).str(&self.system).str(&self.browser);
        w.bool(self.is_debugger).int(self.memory_kb).int(self.reserved);
        w.int(self.garbage_collections).int(self.average_update_ms).int(self.slow_updates);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notices_are_read_in_order() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.short(1).str("spam").int(60).str("").int(77).int(1004).str("12:00");
        w.finish();
        let mut r = Reader::new(&out[6..]);
        let ban = BanInfo::parse(&mut r).unwrap();
        assert_eq!((ban.reason.as_str(), ban.expires_in_seconds, ban.localized_reason.as_str()), ("spam", 60, ""));
        let error = ErrorReport::parse(&mut r).unwrap();
        assert_eq!((error.message_id, error.error_code, error.timestamp.as_str()), (77, 1004, "12:00"));
    }
}
