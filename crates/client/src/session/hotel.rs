use assets::gamedata::Variables;
use proto::messages::HotelAvailability;

const NEW_IDENTITY: &str = "new.identity";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Newcomer {
    #[default]
    Unknown,
    OldIdentity,
    NewIdentity,
    FirstSteps,
}

impl Newcomer {
    pub fn from_level(level: i32) -> Self {
        match level {
            0 => Self::OldIdentity,
            1 => Self::NewIdentity,
            2 => Self::FirstSteps,
            _ => Self::Unknown,
        }
    }

    pub fn is_new(self) -> bool {
        self != Self::OldIdentity
    }

    pub fn enters_newcomer_rooms(self) -> bool {
        self == Self::FirstSteps
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotelStatus {
    pub availability: HotelAvailability,
    pub newcomer: Newcomer,
    pub first_login_of_day: bool,
    pub citizen: bool,
}

impl HotelStatus {
    pub fn is_new_identity(&self, variables: &Variables) -> bool {
        let configured = || variables.get(NEW_IDENTITY).and_then(|value| value.trim().parse::<i32>().ok()).is_some_and(|value| value > 0);
        matches!(self.newcomer, Newcomer::NewIdentity | Newcomer::FirstSteps) || configured()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_but_an_old_identity_counts_as_new() {
        let levels = [-1, 0, 1, 2].map(Newcomer::from_level);
        assert_eq!(levels.map(Newcomer::is_new), [true, false, true, true]);
        assert_eq!(levels.map(Newcomer::enters_newcomer_rooms), [false, false, false, true]);
    }

    #[test]
    fn the_level_or_the_configuration_make_a_new_identity() {
        let is_new = |level: i32, variables: &str| {
            HotelStatus { newcomer: Newcomer::from_level(level), ..HotelStatus::default() }.is_new_identity(&Variables::parse(variables))
        };
        assert_eq!([-1, 0, 1, 2].map(|level| is_new(level, "")), [false, false, true, true]);
        assert!(is_new(0, "new.identity=1\n"));
        assert!(!is_new(0, "new.identity=0\n"));
    }
}
