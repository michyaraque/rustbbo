use crate::modules::game_wired::sources::{CONTEXT, FURNI, GLOBAL, USERS};

pub const MAX_ROWS: usize = 12;
pub const KEY_LENGTH: usize = 40;
pub const MAX_MESSAGE_BYTES: usize = 200;
const MAX_TEXT_BYTES: usize = 3000;
const MAX_INTS_LENGTH: usize = 400;
const MAX_IDS_LENGTH: usize = 240;
const RESERVED_PLACEHOLDER: &str = "trigger_text";
pub const INVALID_DATAFRAME: &str = "wiredfurni.error.link.invalid_dataframe";

pub type Row = (String, String);

pub fn decode(text: &str, count: i32) -> Option<Vec<Row>> {
    let count = usize::try_from(count).ok().filter(|c| *c <= MAX_ROWS)?;
    if text.is_empty() && count == 0 {
        return Some(Vec::new());
    }
    serde_json::from_str::<Vec<Row>>(text).ok().filter(|rows| rows.len() == count)
}

pub fn encode(rows: &[Row]) -> String {
    serde_json::to_string(rows).unwrap_or_default()
}

pub fn normalize_key(key: &str) -> String {
    key.replace('_', " ").trim_matches(|c| c <= ' ').replace(' ', "_").to_lowercase()
}

fn fits_length(text: &str) -> bool {
    (1..=KEY_LENGTH).contains(&text.encode_utf16().count())
}

fn is_word(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn key_error(key: &str) -> Option<&'static str> {
    let key = normalize_key(key);
    if !fits_length(&key) {
        return Some("wiredfurni.error.link.key_length");
    }
    (!is_word(&key)).then_some("wiredfurni.error.variables.name_syntax")
}

pub fn placeholder_error(name: &str) -> Option<&'static str> {
    if !fits_length(name) {
        return Some("wiredfurni.error.placeholder.name_length");
    }
    if !is_word(name) {
        return Some("wiredfurni.error.placeholder.name_syntax");
    }
    name.eq_ignore_ascii_case(RESERVED_PLACEHOLDER).then_some("wiredfurni.error.placeholder.reserved")
}

pub fn is_target(target: i32) -> bool {
    [FURNI, USERS, GLOBAL, CONTEXT].contains(&target)
}

pub fn storage_error(text: &str, ints: &[i32], ids: &[String]) -> Option<&'static str> {
    let ints = ints.iter().map(i32::to_string).collect::<Vec<_>>().join("|");
    let too_large = text.len() > MAX_TEXT_BYTES || ints.len() > MAX_INTS_LENGTH || ids.join("|").len() > MAX_IDS_LENGTH;
    too_large.then_some("wiredfurni.error.link.configuration_too_large")
}
