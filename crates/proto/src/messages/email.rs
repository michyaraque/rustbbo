use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmailStatus {
    pub email: String,
    pub verified: bool,
    pub may_change: bool,
}

impl EmailStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { email: r.string()?, verified: r.bool()?, may_change: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetEmailStatus;

impl Outgoing for GetEmailStatus {
    const NAME: &'static str = "GetEmailStatus";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeEmail(pub String);

impl Outgoing for ChangeEmail {
    const NAME: &'static str = "ChangeEmail";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_reads_the_address_then_both_flags() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("tester@mail.example").bool(false).bool(true);
        w.finish();
        let status = EmailStatus::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(status, EmailStatus { email: "tester@mail.example".into(), verified: false, may_change: true });
    }
}
