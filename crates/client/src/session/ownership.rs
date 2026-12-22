const LAST_CLUB: i32 = i32::MAX;
const FIRST_CLUB: i32 = LAST_CLUB - 65535;
const LAST_TEMPORARY: i32 = FIRST_CLUB - 1;
const FIRST_TEMPORARY: i32 = LAST_TEMPORARY - 16383;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    Player,
    BuildersClub,
    Temporary,
}

impl Ownership {
    pub fn of(furni_id: i32) -> Self {
        match furni_id {
            FIRST_CLUB..=LAST_CLUB => Self::BuildersClub,
            FIRST_TEMPORARY..=LAST_TEMPORARY => Self::Temporary,
            _ => Self::Player,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_ids_belong_to_the_club_and_then_to_wired() {
        assert_eq!(Ownership::of(i32::MAX), Ownership::BuildersClub);
        assert_eq!(Ownership::of(FIRST_CLUB), Ownership::BuildersClub);
        assert_eq!(Ownership::of(LAST_TEMPORARY), Ownership::Temporary);
        assert_eq!(Ownership::of(FIRST_TEMPORARY - 1), Ownership::Player);
    }
}
