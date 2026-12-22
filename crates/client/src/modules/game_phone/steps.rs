use proto::messages::{PhoneCollection, PhoneCollectionState, PhoneStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    AskNumber,
    AskCode,
    Finished,
}

pub fn of_state(state: PhoneCollectionState) -> Option<Step> {
    match (state.collection, state.phone) {
        (PhoneCollection::NeverAgain, _) => None,
        (PhoneCollection::TokenInput, PhoneStatus::NonVerified | PhoneStatus::TokenSent) => Some(Step::AskCode),
        (_, PhoneStatus::NonExisting | PhoneStatus::NonVerified) => Some(Step::AskNumber),
        (_, PhoneStatus::Verified | PhoneStatus::Ok) => Some(Step::Finished),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberAnswer {
    Verified,
    CodeSent,
    Refused,
}

pub fn of_number(status: PhoneStatus) -> Option<NumberAnswer> {
    match status {
        PhoneStatus::Verified => Some(NumberAnswer::Verified),
        PhoneStatus::Ok | PhoneStatus::NonVerified | PhoneStatus::TokenSent => Some(NumberAnswer::CodeSent),
        PhoneStatus::Error | PhoneStatus::RateLimit | PhoneStatus::NumberMistyped | PhoneStatus::NumberAlreadyVerified => {
            Some(NumberAnswer::Refused)
        }
        PhoneStatus::NonExisting | PhoneStatus::TokenMismatch | PhoneStatus::NotFound | PhoneStatus::Other(_) => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeAnswer {
    Verified,
    Refused,
}

pub fn of_code(status: PhoneStatus) -> Option<CodeAnswer> {
    match status {
        PhoneStatus::Verified | PhoneStatus::Ok => Some(CodeAnswer::Verified),
        PhoneStatus::Error => Some(CodeAnswer::Refused),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_decides_what_is_asked() {
        let step = |phone, collection| of_state(PhoneCollectionState { phone, collection, reset_wait_ms: 0 });
        assert_eq!(step(PhoneStatus::NonExisting, PhoneCollection::NeverAgain), None);
        assert_eq!(step(PhoneStatus::NonExisting, PhoneCollection::NonExisting), Some(Step::AskNumber));
        assert_eq!(step(PhoneStatus::TokenSent, PhoneCollection::TokenInput), Some(Step::AskCode));
        assert_eq!(step(PhoneStatus::TokenSent, PhoneCollection::NonExisting), None);
        assert_eq!(step(PhoneStatus::Verified, PhoneCollection::TokenInput), Some(Step::Finished));
    }

    #[test]
    fn a_mismatched_code_gets_no_answer_like_in_the_reference() {
        assert_eq!(of_code(PhoneStatus::TokenMismatch), None);
        assert_eq!(of_code(PhoneStatus::Error), Some(CodeAnswer::Refused));
        assert_eq!(of_number(PhoneStatus::NumberMistyped), Some(NumberAnswer::Refused));
        assert_eq!(of_number(PhoneStatus::TokenSent), Some(NumberAnswer::CodeSent));
    }
}
