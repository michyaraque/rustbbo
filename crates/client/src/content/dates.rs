use jiff::Timestamp;
use jiff::tz::TimeZone;

pub fn day(ms: i64) -> String {
    Timestamp::from_millisecond(ms).map(|moment| local_day(moment, TimeZone::system())).unwrap_or_default()
}

fn local_day(moment: Timestamp, zone: TimeZone) -> String {
    let date = moment.to_zoned_datetime(zone).date();
    written((i32::from(date.day()), i32::from(date.month()), i32::from(date.year())))
}

pub fn written((day, month, year): (i32, i32, i32)) -> String {
    format!("{day:02}/{month:02}/{year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_come_before_months() {
        assert_eq!(local_day(Timestamp::from_second(1_000_000_000).unwrap(), TimeZone::UTC), "09/09/2001");
    }
}
