use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimOutcome {
    Claimed,
    AlreadyClaimed,
    NotFound,
    NotActive,
    Failed,
    Other(i32),
}

impl ClaimOutcome {
    pub fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::Claimed,
            1 => Self::AlreadyClaimed,
            2 => Self::NotFound,
            3 => Self::NotActive,
            4 => Self::Failed,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Claimed => 0,
            Self::AlreadyClaimed => 1,
            Self::NotFound => 2,
            Self::NotActive => 3,
            Self::Failed => 4,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductClaimState {
    pub claim: String,
    pub claimed: bool,
}

impl ProductClaimState {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { claim: r.string()?, claimed: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductClaimResult {
    pub claim: String,
    pub outcome: ClaimOutcome,
}

impl ProductClaimResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { claim: r.string()?, outcome: ClaimOutcome::from_wire(r.int()?) })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasClaimedProduct(pub String);

impl Outgoing for HasClaimedProduct {
    const NAME: &'static str = "HasClaimedProduct";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimProductOption {
    pub claim: String,
    pub option: i32,
}

impl Outgoing for ClaimProductOption {
    const NAME: &'static str = "ClaimProduct";
    fn write(&self, w: &mut Writer) {
        w.str(&self.claim).int(self.option);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimProduct(pub String);

impl Outgoing for ClaimProduct {
    const NAME: &'static str = "ClaimProduct";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_name_their_claim_first() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("lamp").bool(true).str("lamp").int(4);
        w.finish();
        let mut r = Reader::new(&out[6..]);
        assert_eq!(ProductClaimState::parse(&mut r).unwrap(), ProductClaimState { claim: "lamp".into(), claimed: true });
        assert_eq!(ProductClaimResult::parse(&mut r).unwrap(), ProductClaimResult { claim: "lamp".into(), outcome: ClaimOutcome::Failed });
        assert!((0..=5).all(|code| ClaimOutcome::from_wire(code).to_wire() == code));
    }
}
