use crate::content::localization::Params;

const MINUTE: f64 = 60.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
const MONTH: f64 = 30.0 * DAY;
const YEAR: f64 = 365.0 * DAY;

pub fn friendly_key(seconds: f64, suffix: &str, threshold: f64) -> (String, i64) {
    let (unit, size) = if seconds > threshold * YEAR {
        ("years", YEAR)
    } else if seconds > threshold * MONTH {
        ("months", MONTH)
    } else if seconds > threshold * DAY {
        ("days", DAY)
    } else if seconds > threshold * HOUR {
        ("hours", HOUR)
    } else if seconds > threshold * MINUTE {
        ("minutes", MINUTE)
    } else {
        ("seconds", 1.0)
    };
    (format!("friendlytime.{unit}{suffix}"), (seconds / size).round() as i64)
}

pub fn friendly_text(text: impl Fn(&str) -> Option<String>, seconds: f64, suffix: &str, threshold: f64) -> String {
    let (key, amount) = friendly_key(seconds, suffix, threshold);
    text(&key).unwrap_or(key).fill_param("amount", &amount.to_string())
}

pub fn friendly_time(text: impl Fn(&str) -> Option<String>, seconds: f64) -> String {
    friendly_text(text, seconds, ".ago", 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_largest_unit_past_the_threshold() {
        assert_eq!(friendly_key(30.0, ".ago", 1.0), ("friendlytime.seconds.ago".into(), 30));
        assert_eq!(friendly_key(61.0, ".ago", 1.0), ("friendlytime.minutes.ago".into(), 1));
        assert_eq!(friendly_key(3.0 * HOUR, "", 3.0), ("friendlytime.minutes".into(), 180));
        assert_eq!(friendly_key(2.0 * DAY, ".ago", 1.0), ("friendlytime.days.ago".into(), 2));
        assert_eq!(friendly_time(|_| Some("%amount% min ago".into()), 120.0), "2 min ago");
    }
}
