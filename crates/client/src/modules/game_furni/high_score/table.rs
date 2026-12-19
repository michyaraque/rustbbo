const SCORE_TYPES: [&str; 5] = ["perteam", "mostwins", "classic", "fastesttime", "longesttime"];
const CLEAR_TYPES: [&str; 4] = ["alltime", "daily", "weekly", "monthly"];
const TIME_UNITS: [i32; 3] = [60, 60, 24];
const HOUR: i32 = 3600;

fn postfix<'a>(list: &[&'a str], index: i32) -> Option<&'a str> {
    usize::try_from(index).ok().and_then(|i| list.get(i).copied())
}

pub fn is_time(score_type: i32) -> bool {
    postfix(&SCORE_TYPES, score_type).is_some_and(|p| p.contains("time"))
}

pub fn score_type_key(score_type: i32) -> String {
    format!("high.score.display.scoretype.{}", postfix(&SCORE_TYPES, score_type).unwrap_or_default())
}

pub fn clear_type_key(clear_type: i32) -> String {
    format!("high.score.display.cleartype.{}", postfix(&CLEAR_TYPES, clear_type).unwrap_or_default())
}

pub fn score_to_time(score: i32, parts: usize) -> String {
    if !(1..=TIME_UNITS.len()).contains(&parts) {
        return score.to_string();
    }
    let mut text = String::new();
    let mut rest = score;
    for (part, unit) in TIME_UNITS.iter().enumerate().take(parts) {
        let mut digits = if part == parts - 1 {
            rest.to_string()
        } else {
            let value = rest % unit;
            rest /= unit;
            value.to_string()
        };
        if digits.len() < 2 && part < 2 {
            digits.insert(0, '0');
        }
        text = format!("{digits}:{text}");
    }
    text.pop();
    text
}

pub fn score_text(score: i32, time: bool) -> String {
    match (time, score >= HOUR) {
        (false, _) => score.to_string(),
        (true, true) => score_to_time(score, 3),
        (true, false) => score_to_time(score, 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_minutes_and_seconds_and_hours_past_one() {
        assert_eq!(score_text(95, true), "01:35");
        assert_eq!(score_text(5, true), "00:05");
        assert_eq!(score_text(3725, true), "1:02:05");
        assert_eq!(score_text(95, false), "95");
        assert_eq!(score_to_time(42, 0), "42");
    }

    #[test]
    fn the_types_pick_their_localization_keys() {
        assert!(is_time(3) && is_time(4) && !is_time(2) && !is_time(-1));
        assert_eq!(score_type_key(0), "high.score.display.scoretype.perteam");
        assert_eq!(clear_type_key(3), "high.score.display.cleartype.monthly");
    }
}
