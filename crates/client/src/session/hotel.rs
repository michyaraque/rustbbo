use proto::messages::HotelAvailability;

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
}
