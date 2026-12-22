fn find_ignore_case(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let lower = haystack.to_ascii_lowercase();
    lower[from..].find(&needle.to_ascii_lowercase()).map(|i| i + from)
}

fn replace_ignore_case(text: &str, needle: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    while let Some(at) = find_ignore_case(text, needle, start) {
        out.push_str(&text[start..at]);
        out.push_str(value);
        start = at + needle.len();
    }
    out.push_str(&text[start..]);
    out
}

fn plural(text: &str, name: &str, value: &str) -> String {
    let choice = match value.trim().parse::<i64>() {
        Ok(0) => 0,
        Ok(1) => 1,
        _ => 2,
    };
    let open = format!("%{{{name}|");
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    while let Some(at) = find_ignore_case(text, &open, start) {
        let body = at + open.len();
        let Some(end) = text[body..].find('}').map(|e| body + e) else { break };
        let forms: Vec<&str> = text[body..end].split('|').collect();
        if forms.len() != 3 {
            break;
        }
        out.push_str(&text[start..at]);
        out.push_str(forms[choice]);
        start = end + 1;
    }
    out.push_str(&text[start..]);
    replace_ignore_case(&out, "%%", value)
}

pub fn fill(text: &str, name: &str, value: &str) -> String {
    let filled = replace_ignore_case(text, &format!("%{name}%"), value);
    if find_ignore_case(&filled, &format!("%{{{name}"), 0).is_some() { plural(&filled, name, value) } else { filled }
}

pub fn locale_time(ms: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned_datetime(zone.clone()).strftime("%-m/%-d/%Y, %-I:%M:%S %p").to_string())
        .unwrap_or_default()
}

pub trait Params {
    fn fill_param(&self, name: &str, value: &str) -> String;
}

impl Params for str {
    fn fill_param(&self, name: &str, value: &str) -> String {
        fill(self, name, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_match_any_case_and_pick_plurals() {
        assert_eq!(fill("Chats (%OPEN_CHAT_COUNT%)", "open_chat_count", "2"), "Chats (2)");
        assert_eq!(fill("%{count|no friends|one friend|%% friends}", "count", "0"), "no friends");
        assert_eq!(fill("%{count|no friends|one friend|%% friends}", "count", "4"), "4 friends");
    }
}
