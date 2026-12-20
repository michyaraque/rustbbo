use proto::messages::LeaderboardRow;

pub const EMPTY: &str = "-";
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const MINUTES_AGO: &str = "wiredfurni.variable_leaderboard.minutes_ago";
const MINUTES_AGO_DEFAULT: &str = "%minutes%m ago";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Username,
    Value,
    LastUpdate,
    Creation,
    Level,
    TextConnection,
    Other,
}

impl Column {
    pub fn of(kind: i32) -> Self {
        match kind {
            0 => Self::Username,
            1 => Self::Value,
            2 => Self::LastUpdate,
            3 => Self::Creation,
            4 => Self::Level,
            5 => Self::TextConnection,
            _ => Self::Other,
        }
    }
}

pub fn pixel_width(width: i32) -> i32 {
    match width {
        1 => 90,
        2 => 120,
        3 => 170,
        _ => 70,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

pub fn moment(ms: i64) -> Option<Moment> {
    let zoned = jiff::Timestamp::from_millisecond(ms).ok()?.to_zoned_datetime(jiff::tz::TimeZone::system());
    Some(Moment {
        year: zoned.year() as i32,
        month: zoned.month() as u32,
        day: zoned.day() as u32,
        hour: zoned.hour() as u32,
        minute: zoned.minute() as u32,
    })
}

pub fn format_value(value: &str) -> String {
    let (sign, digits) = match value.as_bytes().first() {
        Some(b'-' | b'+') => value.split_at(1),
        Some(_) => ("", value),
        None => return String::new(),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return value.to_string();
    }
    let head = match digits.len() % 3 {
        0 => 3,
        n => n,
    };
    let mut out = String::with_capacity(value.len() + digits.len() / 3);
    out.push_str(sign);
    out.push_str(&digits[..head]);
    for group in digits.as_bytes()[head..].chunks(3) {
        out.push(',');
        out.push_str(std::str::from_utf8(group).unwrap_or_default());
    }
    out
}

pub fn format_time(ms: i64, now_ms: i64, text: &impl Fn(&str) -> Option<String>, moment: impl Fn(i64) -> Option<Moment>) -> String {
    if ms <= 0 {
        return EMPTY.into();
    }
    let elapsed = now_ms - ms;
    if (0..HOUR_MS).contains(&elapsed) {
        let minutes = (elapsed / MINUTE_MS).max(1);
        let template = text(MINUTES_AGO).unwrap_or_else(|| MINUTES_AGO_DEFAULT.into());
        return crate::content::localization::fill(&template, "minutes", &minutes.to_string());
    }
    let (Some(at), Some(now)) = (moment(ms), moment(now_ms)) else { return EMPTY.into() };
    if (at.year, at.month, at.day) == (now.year, now.month, now.day) {
        return format!("{:02}:{:02}", at.hour, at.minute);
    }
    let month = text(&format!("wiredfurni.params.time.month.{}", at.month)).unwrap_or_default();
    let month = month.strip_suffix('.').unwrap_or(&month);
    let day = format!("{month} {}", at.day);
    if at.year == now.year { day } else { format!("{day}, {}", at.year) }
}

pub fn cell(column: Column, row: &LeaderboardRow, now_ms: i64, text: &impl Fn(&str) -> Option<String>) -> String {
    match column {
        Column::Value => match format_value(&row.raw_value) {
            v if v.is_empty() => EMPTY.into(),
            v => v,
        },
        Column::LastUpdate => format_time(row.last_update_time, now_ms, text, moment),
        Column::Creation => format_time(row.creation_time, now_ms, text, moment),
        Column::Level => row.level.as_deref().map_or_else(|| EMPTY.into(), format_value),
        Column::TextConnection => row.text_connection.clone().unwrap_or_else(|| EMPTY.into()),
        Column::Username | Column::Other => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_get_thousands_separators_and_other_text_stays() {
        assert_eq!(format_value("1234567"), "1,234,567");
        assert_eq!(format_value("-1234"), "-1,234");
        assert_eq!(format_value("+999"), "+999");
        assert_eq!(format_value("12a"), "12a");
        assert_eq!(format_value("-"), "-");
        assert_eq!(format_value(""), "");
    }

    #[test]
    fn times_read_as_minutes_ago_then_clock_then_date() {
        let text = |key: &str| match key {
            "wiredfurni.params.time.month.3" => Some("Mar.".to_string()),
            _ => None,
        };
        let fixed = |ms: i64| {
            Some(match ms {
                1 => Moment { year: 2026, month: 3, day: 4, hour: 9, minute: 5 },
                2 => Moment { year: 2026, month: 3, day: 4, hour: 18, minute: 0 },
                3 => Moment { year: 2026, month: 5, day: 1, hour: 0, minute: 0 },
                _ => Moment { year: 2027, month: 1, day: 1, hour: 0, minute: 0 },
            })
        };
        assert_eq!(format_time(0, 10, &text, fixed), "-");
        assert_eq!(format_time(1_000, 1_000 + 30_000, &text, fixed), "1m ago");
        assert_eq!(format_time(1_000, 1_000 + 5 * MINUTE_MS, &text, fixed), "5m ago");
        assert_eq!(format_time(1, 2 + 2 * HOUR_MS, &text, |ms| fixed(if ms == 1 { 1 } else { 2 })), "09:05");
        assert_eq!(format_time(1, 3 + 2 * HOUR_MS, &text, |ms| fixed(if ms == 1 { 1 } else { 3 })), "Mar 4");
        assert_eq!(format_time(1, 9 + 2 * HOUR_MS, &text, |ms| fixed(if ms == 1 { 1 } else { 9 })), "Mar 4, 2026");
        assert_eq!(pixel_width(3), 170);
        assert_eq!((Column::of(0), Column::of(5), Column::of(9)), (Column::Username, Column::TextConnection, Column::Other));
    }
}
