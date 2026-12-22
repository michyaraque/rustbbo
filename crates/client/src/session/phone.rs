use assets::gamedata::Variables;
use proto::messages::{PhoneCollection, PhoneCollectionState, PhoneStatus};

const ENABLED: &str = "sms.identity.verification.enabled";
const BUTTON: &str = "sms.identity.verification.button.enabled";
const VERIFICATION: &str = "phone.verification.status";
const COLLECTION: &str = "phone.collection.status";

pub fn enabled(variables: &Variables) -> bool {
    variables.boolean(ENABLED)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhoneVerification {
    reported: Option<PhoneCollectionState>,
}

fn configured(variables: &Variables, key: &str) -> i32 {
    variables.get(key).and_then(|value| value.trim().parse().ok()).unwrap_or_default()
}

impl PhoneVerification {
    pub fn report(&mut self, state: PhoneCollectionState) {
        self.reported = Some(state);
    }

    fn status(self, variables: &Variables) -> PhoneStatus {
        self.reported.map_or_else(|| PhoneStatus::from_wire(configured(variables, VERIFICATION)), |state| state.phone)
    }

    fn collection(self, variables: &Variables) -> PhoneCollection {
        self.reported.map_or_else(|| PhoneCollection::from_wire(configured(variables, COLLECTION)), |state| state.collection)
    }

    pub fn can_restart(self, variables: &Variables) -> bool {
        let refused = match self.collection(variables) {
            PhoneCollection::NeverAgain => true,
            PhoneCollection::NonExisting => variables.boolean(BUTTON),
            _ => false,
        };
        enabled(variables) && refused && self.status(variables) != PhoneStatus::Verified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarting_follows_the_verification_variables() {
        let restarts = |vars: &str| PhoneVerification::default().can_restart(&Variables::parse(vars));
        assert!(!restarts(""));
        assert!(restarts("sms.identity.verification.enabled=true\nphone.collection.status=2"));
        assert!(!restarts("sms.identity.verification.enabled=true\nphone.collection.status=0"));
        assert!(restarts("sms.identity.verification.enabled=1\nsms.identity.verification.button.enabled=true"));
        assert!(!restarts("sms.identity.verification.enabled=true\nphone.collection.status=2\nphone.verification.status=2"));
    }

    #[test]
    fn what_the_hotel_reports_replaces_the_variables() {
        let variables = Variables::parse("sms.identity.verification.enabled=true\nphone.collection.status=2");
        let mut phone = PhoneVerification::default();
        let state = |phone, collection| PhoneCollectionState { phone, collection, reset_wait_ms: 0 };
        phone.report(state(PhoneStatus::NonExisting, PhoneCollection::Minimized));
        assert!(!phone.can_restart(&variables));
        phone.report(state(PhoneStatus::NonExisting, PhoneCollection::NeverAgain));
        assert!(phone.can_restart(&variables));
        phone.report(state(PhoneStatus::Verified, PhoneCollection::NeverAgain));
        assert!(!phone.can_restart(&variables));
    }
}
