use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use plugins::api::{Again, ClockHost, Date, Weekday};
use plugins::rhythm::Rhythm;

use super::Desk;

const MILLIS: i64 = 1_000;

fn weekday(day: jiff::civil::Weekday) -> Weekday {
    match day {
        jiff::civil::Weekday::Monday => Weekday::Monday,
        jiff::civil::Weekday::Tuesday => Weekday::Tuesday,
        jiff::civil::Weekday::Wednesday => Weekday::Wednesday,
        jiff::civil::Weekday::Thursday => Weekday::Thursday,
        jiff::civil::Weekday::Friday => Weekday::Friday,
        jiff::civil::Weekday::Saturday => Weekday::Saturday,
        jiff::civil::Weekday::Sunday => Weekday::Sunday,
    }
}

pub fn date_of(at: Timestamp) -> Date {
    date(&at.to_zoned_datetime(TimeZone::system()))
}

fn date(at: &ZonedDateTime) -> Date {
    Date {
        year: at.year(),
        month: at.month().unsigned_abs(),
        day: at.day().unsigned_abs(),
        weekday: weekday(at.weekday()),
        hour: at.hour().unsigned_abs(),
        minute: at.minute().unsigned_abs(),
        second: at.second().unsigned_abs(),
    }
}

impl ClockHost for Desk<'_, '_> {
    fn now(&mut self) -> Date {
        date_of(Timestamp::now())
    }

    fn seconds(&mut self) -> i64 {
        platform::clock::unix_millis() / MILLIS
    }

    fn open_for(&mut self) -> Duration {
        Duration::try_from_secs_f64(self.ctx.time()).unwrap_or_default()
    }

    fn wake(&mut self, number: u32, wait: Duration, again: Again) {
        let rhythm = Rhythm::of(self.kept.rhythm, again);
        self.kept.errands.wake(self.ctx.time(), (number, rhythm), wait, again);
    }

    fn forget(&mut self, number: u32) {
        self.kept.errands.forget(number);
    }

    fn automate(&mut self, number: u32, period: Duration) {
        self.kept.errands.wake(self.ctx.time(), (number, Rhythm::Automated), period, Again::Always);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_told_in_its_time_zone() {
        let at: ZonedDateTime = "2026-02-03T04:05:06+00:00[UTC]".parse().expect("a date");
        let told = Date { year: 2026, month: 2, day: 3, weekday: Weekday::Tuesday, hour: 4, minute: 5, second: 6 };
        assert_eq!(date(&at), told);
    }
}
