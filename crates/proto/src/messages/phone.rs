use std::fmt;

use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

const HIDDEN: &str = "<hidden>";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneStatus {
    NonExisting,
    TokenSent,
    Verified,
    Ok,
    Error,
    RateLimit,
    NumberMistyped,
    TokenMismatch,
    NotFound,
    NonVerified,
    NumberAlreadyVerified,
    Other(i32),
}

impl PhoneStatus {
    pub fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::NonExisting,
            1 => Self::TokenSent,
            2 => Self::Verified,
            3 => Self::Ok,
            4 => Self::Error,
            5 => Self::RateLimit,
            6 => Self::NumberMistyped,
            7 => Self::TokenMismatch,
            8 => Self::NotFound,
            9 => Self::NonVerified,
            10 => Self::NumberAlreadyVerified,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::NonExisting => 0,
            Self::TokenSent => 1,
            Self::Verified => 2,
            Self::Ok => 3,
            Self::Error => 4,
            Self::RateLimit => 5,
            Self::NumberMistyped => 6,
            Self::TokenMismatch => 7,
            Self::NotFound => 8,
            Self::NonVerified => 9,
            Self::NumberAlreadyVerified => 10,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneCollection {
    NonExisting,
    Minimized,
    NeverAgain,
    TokenInput,
    Other(i32),
}

impl PhoneCollection {
    pub fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::NonExisting,
            1 => Self::Minimized,
            2 => Self::NeverAgain,
            3 => Self::TokenInput,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::NonExisting => 0,
            Self::Minimized => 1,
            Self::NeverAgain => 2,
            Self::TokenInput => 3,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneCollectionState {
    pub phone: PhoneStatus,
    pub collection: PhoneCollection,
    pub reset_wait_ms: i32,
}

impl PhoneCollectionState {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { phone: PhoneStatus::from_wire(r.int()?), collection: PhoneCollection::from_wire(r.int()?), reset_wait_ms: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.phone.to_wire()).int(self.collection.to_wire()).int(self.reset_wait_ms);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneResult {
    pub status: PhoneStatus,
    pub reset_wait_ms: i32,
}

impl PhoneResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { status: PhoneStatus::from_wire(r.int()?), reset_wait_ms: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.status.to_wire()).int(self.reset_wait_ms);
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TryPhoneNumber {
    pub country: String,
    pub number: String,
}

impl fmt::Debug for TryPhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TryPhoneNumber").field("country", &HIDDEN).field("number", &HIDDEN).finish()
    }
}

impl Outgoing for TryPhoneNumber {
    const NAME: &'static str = "TryPhoneNumber";
    fn write(&self, w: &mut Writer) {
        w.str(&self.country).str(&self.number);
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifyCode(pub String);

impl fmt::Debug for VerifyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("VerifyCode").field(&HIDDEN).finish()
    }
}

impl Outgoing for VerifyCode {
    const NAME: &'static str = "VerifyCode";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetPhoneNumberVerificationStatus(pub PhoneCollection);

impl Outgoing for SetPhoneNumberVerificationStatus {
    const NAME: &'static str = "SetPhoneNumberVerificationStatus";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.to_wire());
    }
}

empty_message!(ResetPhoneNumberState);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_a_round_trip() {
        assert!((0..=11).all(|code| PhoneStatus::from_wire(code).to_wire() == code));
        assert!((0..=4).all(|code| PhoneCollection::from_wire(code).to_wire() == code));
    }

    #[test]
    fn the_state_names_the_phone_before_the_collection() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(9).int(3).int(60_000);
        w.finish();
        let state = PhoneCollectionState::parse(&mut Reader::new(&out[6..])).unwrap();
        let expected =
            PhoneCollectionState { phone: PhoneStatus::NonVerified, collection: PhoneCollection::TokenInput, reset_wait_ms: 60_000 };
        assert_eq!(state, expected);
    }

    #[test]
    fn numbers_and_codes_never_reach_a_log() {
        let number = TryPhoneNumber { country: "FI".into(), number: "5550100".into() };
        let shown = format!("{number:?} {:?}", VerifyCode("ABC123".into()));
        assert!(!shown.contains("5550100") && !shown.contains("FI") && !shown.contains("ABC123"));
    }
}
