use std::time::Duration;

use crate::api::{Date, Weekday};

const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;
const MINUTE: u64 = 60;
/// Monday, the 3rd of June of 2030, at twelve.
pub const START: Duration = Duration::from_secs(1_906_718_400);

/// The date of so many seconds since 1970.
pub fn date(since: Duration) -> Date {
    let (days, rest) = (since.as_secs() / DAY, since.as_secs() % DAY);
    let shifted = days + 719_468;
    let (era, of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * of_year + 2) / 153;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    Date {
        year: (year_of_era + era * 400 + u64::from(month <= 2)) as i16,
        month: month as u8,
        day: (of_year - (153 * from_march + 2) / 5 + 1) as u8,
        weekday: Weekday::ALL[((days + 3) % 7) as usize],
        hour: (rest / HOUR) as u8,
        minute: (rest % HOUR / MINUTE) as u8,
        second: (rest % MINUTE) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seconds_become_a_date() {
        let start = date(START);
        assert_eq!((start.year, start.month, start.day, start.hour, start.weekday), (2030, 6, 3, 12, Weekday::Monday));
        let leap = date(Duration::from_secs(1_709_251_199));
        assert_eq!((leap.year, leap.month, leap.day, leap.hour, leap.minute, leap.second), (2024, 2, 29, 23, 59, 59));
        assert_eq!(date(Duration::ZERO).weekday, Weekday::Thursday);
    }
}
