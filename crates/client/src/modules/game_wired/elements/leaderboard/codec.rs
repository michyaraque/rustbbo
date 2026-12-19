use proto::messages::{LEADERBOARD_PAGE_SIZES, LeaderboardColumn, LeaderboardLocation};

use super::config::{Config, Filter, NULL_VARIABLE_ID, OPERAND_LITERAL, OPERAND_VARIABLE};

pub const MIN_TITLE_LENGTH: usize = 1;
pub const MAX_TITLE_LENGTH: usize = 50;
pub const MAX_DESCRIPTION_LENGTH: usize = 80;
pub const MIN_COLUMN_LABEL_LENGTH: usize = 2;
pub const MAX_COLUMN_LABEL_LENGTH: usize = 12;
pub const MIN_OVERRIDE_LENGTH: usize = 1;
pub const MAX_OVERRIDE_LENGTH: usize = 22;
pub const MAX_COLUMNS: usize = 4;
pub const MAX_SELECTABLE_CHOICES: usize = 10;
pub const MIN_OFFSET_X: i32 = -32;
pub const MAX_OFFSET_X: i32 = 32;
const VARIABLE_ID_COUNT: usize = 12;
const STRING_FIELD_COUNT: usize = 17;
const MAX_DISPLAY_OVERRIDES: usize = 10;
const MAX_INT_PARAMS_STORAGE_LENGTH: usize = 400;
const MAX_VARIABLE_IDS_STORAGE_LENGTH: usize = 240;
const MAX_STRING_PARAM_UTF8_LENGTH: usize = 1000;
const COLUMN_WIDTH_PARAM_OFFSET: usize = 14;
const PAGE_SIZE_PARAM: usize = 18;
const MIN_INT_PARAMS_LENGTH: usize = 14;
const MAX_SIGNED_LONG: &str = "9223372036854775807";
const MIN_SIGNED_LONG_MAGNITUDE: &str = "9223372036854775808";
const DEFAULT_USERNAME_LABEL: &str = "Username";
const DEFAULT_VALUE_LABEL: &str = "Value";
const NO_VARIABLE_ID: &str = "n";
const SEPARATOR: char = '\t';
pub const UNUSED: i32 = -1;
pub const USERNAME: i32 = 0;
pub const VALUE: i32 = 1;
const LAST_UPDATE: i32 = 2;
const CREATION: i32 = 3;
const LEVEL: i32 = 4;
const TEXT_CONNECTION: i32 = 5;
pub const WIDTH_SMALL: i32 = 0;
const WIDTH_MEDIUM: i32 = 1;
const WIDTH_LARGE: i32 = 2;
pub const WIDTH_XL: i32 = 3;
pub const SORT_HIGHEST_VALUE: i32 = 0;
const SORT_LATEST_UPDATE: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    pub int_params: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub string_param: String,
}

fn invalid<T>(reason: &str) -> Result<T, Invalid> {
    Err(Invalid(format!("Invalid variable leaderboard configuration: {reason}")))
}

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn has_length(text: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&length(text))
}

pub fn is_null_variable_id(id: &str) -> bool {
    id == NULL_VARIABLE_ID || id == NO_VARIABLE_ID
}

fn canonical(id: &str) -> String {
    if is_null_variable_id(id) { NULL_VARIABLE_ID.into() } else { id.into() }
}

fn is_populated(id: &str) -> bool {
    !id.is_empty() && !is_null_variable_id(id)
}

pub fn valid_width(width: i32) -> bool {
    (WIDTH_SMALL..=WIDTH_XL).contains(&width)
}

pub fn default_width(kind: i32) -> i32 {
    match kind {
        USERNAME => WIDTH_XL,
        TEXT_CONNECTION => WIDTH_LARGE,
        LAST_UPDATE | CREATION => WIDTH_MEDIUM,
        _ => WIDTH_SMALL,
    }
}

fn validate_sort_mode(mode: i32) -> Result<(), Invalid> {
    if (SORT_HIGHEST_VALUE..=SORT_LATEST_UPDATE).contains(&mode) { Ok(()) } else { invalid(&format!("unknown sort mode {mode}")) }
}

fn validate_column_type(kind: i32) -> Result<(), Invalid> {
    match kind {
        UNUSED | USERNAME | VALUE | LAST_UPDATE | CREATION | LEVEL | TEXT_CONNECTION => Ok(()),
        _ => invalid(&format!("unknown column type {kind}")),
    }
}

fn validate_operand(kind: i32) -> Result<(), Invalid> {
    if kind == OPERAND_LITERAL || kind == OPERAND_VARIABLE { Ok(()) } else { invalid(&format!("unknown operand kind {kind}")) }
}

fn decode_bool(value: i32, name: &str) -> Result<bool, Invalid> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => invalid(&format!("{name} must be zero or one")),
    }
}

fn canonical_unsigned(digits: &str) -> bool {
    !digits.is_empty() && !(digits.len() > 1 && digits.starts_with('0')) && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_canonical_signed_long(text: &str) -> bool {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if !canonical_unsigned(digits) || (negative && digits == "0") {
        return false;
    }
    let limit = if negative { MIN_SIGNED_LONG_MAGNITUDE } else { MAX_SIGNED_LONG };
    if digits.len() != limit.len() { digits.len() < limit.len() } else { digits <= limit }
}

fn validate_storage(int_params: &[i32], variable_ids: &[String], string_param: &str) -> Result<(), Invalid> {
    let ints = int_params.iter().map(i32::to_string).collect::<Vec<_>>().join("|");
    if length(&ints) > MAX_INT_PARAMS_STORAGE_LENGTH {
        return invalid("integer parameters exceed storage limit");
    }
    if length(&variable_ids.join("|")) > MAX_VARIABLE_IDS_STORAGE_LENGTH {
        return invalid("variable IDs exceed storage limit");
    }
    if string_param.len() > MAX_STRING_PARAM_UTF8_LENGTH {
        return invalid("string parameter exceeds storage limit");
    }
    Ok(())
}

fn decode_strings(param: &str) -> Vec<String> {
    let parts: Vec<&str> = param.split(SEPARATOR).collect();
    (0..STRING_FIELD_COUNT).map(|i| parts.get(i).copied().unwrap_or_default().to_string()).collect()
}

fn unpublished() -> Config {
    Config::new(
        String::new(),
        String::new(),
        vec![
            LeaderboardColumn { kind: USERNAME, label: DEFAULT_USERNAME_LABEL.into(), width: WIDTH_XL },
            LeaderboardColumn { kind: VALUE, label: DEFAULT_VALUE_LABEL.into(), width: WIDTH_SMALL },
        ],
        SORT_HIGHEST_VALUE,
        Filter::disabled(),
        LeaderboardLocation::default(),
    )
}

pub fn fallback() -> Config {
    unpublished()
}

pub fn decode(int_params: &[i32], variable_ids: &[String], string_param: &str) -> Result<Config, Invalid> {
    if variable_ids.iter().any(String::is_empty) {
        return invalid("variable IDs must contain nonempty Strings");
    }
    validate_storage(int_params, variable_ids, string_param)?;
    if string_param.is_empty() {
        return Ok(unpublished());
    }
    if int_params.len() < MIN_INT_PARAMS_LENGTH {
        return invalid(&format!("expected at least {MIN_INT_PARAMS_LENGTH} integer parameters"));
    }
    if variable_ids.len() < VARIABLE_ID_COUNT {
        return invalid(&format!("expected at least {VARIABLE_ID_COUNT} variable IDs"));
    }
    let sort_mode = int_params[0];
    validate_sort_mode(sort_mode)?;
    let count = int_params[1];
    if !(1..=MAX_COLUMNS as i32).contains(&count) {
        return invalid("invalid column count");
    }
    let strings = decode_strings(string_param);
    let mut columns = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let kind = int_params[2 + i];
        validate_column_type(kind)?;
        if kind == UNUSED {
            return invalid("active column cannot be unused");
        }
        let width =
            int_params.get(COLUMN_WIDTH_PARAM_OFFSET + i).copied().filter(|w| valid_width(*w)).unwrap_or_else(|| default_width(kind));
        columns.push(LeaderboardColumn { kind, label: strings[2 + i].clone(), width });
    }
    let enabled = decode_bool(int_params[6], "filter enabled")?;
    let comparison = enabled && decode_bool(int_params[7], "comparison enabled")?;
    let operand = if comparison { int_params[8] } else { OPERAND_LITERAL };
    if comparison {
        validate_operand(operand)?;
    }
    let overrides = int_params[9];
    if !(0..=MAX_DISPLAY_OVERRIDES as i32).contains(&overrides) {
        return invalid("invalid display override count");
    }
    let variable_id = if enabled { canonical(&variable_ids[0]) } else { NULL_VARIABLE_ID.into() };
    if enabled && is_null_variable_id(&variable_id) {
        return invalid("enabled filter requires a variable ID");
    }
    let (mut operand_variable_id, mut literal) = (NULL_VARIABLE_ID.to_string(), String::new());
    if comparison {
        if operand == OPERAND_LITERAL {
            literal = strings[6].clone();
            if !is_canonical_signed_long(&literal) {
                return invalid("literal comparison must contain a canonical signed 64-bit literal");
            }
        } else {
            operand_variable_id = canonical(&variable_ids[1]);
            if is_null_variable_id(&operand_variable_id) {
                return invalid("global comparison requires a variable ID");
            }
        }
    }
    let mut display = Vec::with_capacity(overrides as usize);
    for i in 0..overrides as usize {
        let (id, name) = (&variable_ids[2 + i], &strings[7 + i]);
        if is_null_variable_id(id) || name.is_empty() {
            return invalid("populated display override must have an ID and name");
        }
        if display.iter().any(|(d, _): &(String, String)| d == id) {
            return invalid("duplicate display override ID");
        }
        display.push((id.clone(), name.clone()));
    }
    let location =
        LeaderboardLocation { tile_x: int_params[10], tile_y: int_params[11], offset_x: int_params[12], altitude: int_params[13] };
    let filter = Filter { enabled, variable_id, comparison, operand, operand_variable_id, literal };
    let mut config = Config::new(strings[0].clone(), strings[1].clone(), columns, sort_mode, filter, location);
    config.page_size_option = int_params.get(PAGE_SIZE_PARAM).copied().unwrap_or(0);
    config.set_display_overrides(display);
    validate(&config)?;
    Ok(config)
}

pub fn encode(config: &Config) -> Result<Encoded, Invalid> {
    validate(config)?;
    let columns = &config.columns;
    let overrides: Vec<&str> = config.display_override_ids().collect();
    let mut int_params = vec![config.sort_mode, columns.len() as i32];
    int_params.extend((0..MAX_COLUMNS).map(|i| columns.get(i).map_or(UNUSED, |c| c.kind)));
    let f = &config.filter;
    let l = config.location;
    int_params.extend([
        f.enabled as i32,
        f.comparison as i32,
        f.operand,
        overrides.len() as i32,
        l.tile_x,
        l.tile_y,
        l.offset_x,
        l.altitude,
    ]);
    int_params.extend((0..MAX_COLUMNS).map(|i| columns.get(i).map_or(WIDTH_SMALL, |c| c.width)));
    int_params.push(config.page_size_option);
    let mut variable_ids = vec![canonical(&f.variable_id), canonical(&f.operand_variable_id)];
    variable_ids.extend(overrides.iter().map(|id| id.to_string()));
    variable_ids.resize(VARIABLE_ID_COUNT.max(variable_ids.len()), NULL_VARIABLE_ID.into());
    let mut strings = vec![config.title.clone(), config.description.clone()];
    strings.extend((0..MAX_COLUMNS).map(|i| columns.get(i).map(|c| c.label.clone()).unwrap_or_default()));
    strings.push(f.literal.clone());
    strings.extend(overrides.iter().map(|id| config.display_override(id).unwrap_or_default().to_string()));
    strings.resize(STRING_FIELD_COUNT.max(strings.len()), String::new());
    if strings.len() != STRING_FIELD_COUNT {
        return invalid("incorrect string field count");
    }
    let string_param = strings.join(&SEPARATOR.to_string());
    validate_storage(&int_params, &variable_ids, &string_param)?;
    Ok(Encoded { int_params, variable_ids, string_param })
}

fn validate_filter(f: &Filter) -> Result<(), Invalid> {
    if !f.enabled {
        if !is_null_variable_id(&f.variable_id)
            || !is_null_variable_id(&f.operand_variable_id)
            || f.comparison
            || f.operand != OPERAND_LITERAL
            || !f.literal.is_empty()
        {
            return invalid("disabled filter must be canonical");
        }
        return Ok(());
    }
    if !is_populated(&f.variable_id) {
        return invalid("enabled filter requires a variable ID");
    }
    if !f.comparison {
        if !is_null_variable_id(&f.operand_variable_id) || f.operand != OPERAND_LITERAL || !f.literal.is_empty() {
            return invalid("disabled comparison must be canonical");
        }
        return Ok(());
    }
    if f.operand == OPERAND_LITERAL {
        if !is_null_variable_id(&f.operand_variable_id) || !is_canonical_signed_long(&f.literal) {
            return invalid("literal comparison must contain a canonical signed 64-bit literal");
        }
    } else if f.operand == OPERAND_VARIABLE && (!is_populated(&f.operand_variable_id) || !f.literal.is_empty()) {
        return invalid("global comparison must contain a global variable ID only");
    }
    Ok(())
}

pub fn validate(config: &Config) -> Result<(), Invalid> {
    if !has_length(&config.title, MIN_TITLE_LENGTH, MAX_TITLE_LENGTH) {
        return invalid("invalid title length");
    }
    if !has_length(&config.description, 0, MAX_DESCRIPTION_LENGTH) {
        return invalid("invalid description length");
    }
    validate_sort_mode(config.sort_mode)?;
    if !(0..LEADERBOARD_PAGE_SIZES.len() as i32).contains(&config.page_size_option) {
        return invalid("invalid page size option");
    }
    validate_operand(config.filter.operand)?;
    let columns = &config.columns;
    if columns.is_empty() || columns.len() > MAX_COLUMNS {
        return invalid("invalid column count");
    }
    if columns[0].kind != USERNAME {
        return invalid("first column must be Username");
    }
    let mut seen = Vec::with_capacity(columns.len());
    for column in columns {
        validate_column_type(column.kind)?;
        if column.kind == UNUSED {
            return invalid("active column cannot be unused");
        }
        if seen.contains(&column.kind) {
            return invalid("duplicate column type");
        }
        seen.push(column.kind);
        if !has_length(&column.label, MIN_COLUMN_LABEL_LENGTH, MAX_COLUMN_LABEL_LENGTH) {
            return invalid("invalid column label length");
        }
        if !valid_width(column.width) {
            return invalid("invalid column width");
        }
    }
    validate_filter(&config.filter)?;
    if config.display_override_count() > MAX_DISPLAY_OVERRIDES {
        return invalid("too many display overrides");
    }
    for id in config.display_override_ids() {
        if is_null_variable_id(id) {
            return invalid("display override requires a variable ID");
        }
        if !has_length(config.display_override(id).unwrap_or_default(), MIN_OVERRIDE_LENGTH, MAX_OVERRIDE_LENGTH) {
            return invalid("invalid display override length");
        }
    }
    if !(MIN_OFFSET_X..=MAX_OFFSET_X).contains(&config.location.offset_x) {
        return invalid("offsetX must be between -32 and 32");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Config {
        let mut config = fallback();
        config.title = "Top".into();
        config.description = "Best of the week".into();
        config.columns.push(LeaderboardColumn { kind: LAST_UPDATE, label: "Seen".into(), width: WIDTH_MEDIUM });
        config.page_size_option = 2;
        config.location = LeaderboardLocation { tile_x: 4, tile_y: 7, offset_x: -12, altitude: 30 };
        config.filter = Filter {
            enabled: true,
            variable_id: "31".into(),
            comparison: true,
            operand: OPERAND_LITERAL,
            operand_variable_id: NULL_VARIABLE_ID.into(),
            literal: "-25".into(),
        };
        config.set_display_overrides([
            ("17".to_string(), "Gold".to_string()),
            ("12".to_string(), "Silver".to_string()),
            ("19".to_string(), String::new()),
        ]);
        config
    }

    #[test]
    fn a_configuration_survives_a_round_trip() {
        let config = sample();
        let encoded = encode(&config).unwrap();
        assert_eq!(&encoded.int_params[..10], &[0, 3, USERNAME, VALUE, LAST_UPDATE, UNUSED, 1, 1, OPERAND_LITERAL, 2]);
        assert_eq!(&encoded.int_params[10..], &[4, 7, -12, 30, WIDTH_XL, WIDTH_SMALL, WIDTH_MEDIUM, WIDTH_SMALL, 2]);
        assert_eq!(&encoded.variable_ids[..4], &["31".to_string(), "0".into(), "12".into(), "17".into()]);
        assert_eq!(encoded.variable_ids.len(), 12);
        assert_eq!(encoded.string_param.split('\t').count(), 17);
        let decoded = decode(&encoded.int_params, &encoded.variable_ids, &encoded.string_param).unwrap();
        assert_eq!(decoded, config);
    }

    #[test]
    fn an_unpublished_box_starts_from_the_default_columns() {
        let config = decode(&[], &[], "").unwrap();
        assert_eq!(
            config.columns.iter().map(|c| (c.kind, c.label.as_str())).collect::<Vec<_>>(),
            vec![(USERNAME, "Username"), (VALUE, "Value")]
        );
        assert!(validate(&config).is_err());
    }

    #[test]
    fn rules_reject_what_the_reference_rejects() {
        let mut config = sample();
        config.columns[0].kind = VALUE;
        assert!(encode(&config).is_err());
        let mut config = sample();
        config.columns[1].label = "X".into();
        assert!(encode(&config).is_err());
        let mut config = sample();
        config.location.offset_x = 33;
        assert!(encode(&config).is_err());
        let mut config = sample();
        config.filter.literal = "007".into();
        assert!(encode(&config).is_err());
        let mut config = sample();
        config.filter = Filter { enabled: false, ..config.filter.clone() };
        assert!(encode(&config).is_err());
    }

    #[test]
    fn signed_longs_must_be_canonical_and_in_range() {
        assert!(is_canonical_signed_long("9223372036854775807"));
        assert!(is_canonical_signed_long("-9223372036854775808"));
        assert!(!is_canonical_signed_long("9223372036854775808"));
        assert!(!is_canonical_signed_long("-0"));
        assert!(!is_canonical_signed_long("+1"));
        assert!(!is_canonical_signed_long(""));
        assert!(is_canonical_signed_long("0"));
    }

    #[test]
    fn decoding_repairs_bad_widths_and_rejects_short_parameters() {
        let encoded = encode(&sample()).unwrap();
        let mut ints = encoded.int_params.clone();
        ints[COLUMN_WIDTH_PARAM_OFFSET + 1] = 9;
        let decoded = decode(&ints, &encoded.variable_ids, &encoded.string_param).unwrap();
        assert_eq!(decoded.columns[1].width, default_width(VALUE));
        assert!(decode(&ints[..10], &encoded.variable_ids, &encoded.string_param).is_err());
        assert!(decode(&encoded.int_params, &encoded.variable_ids[..5], &encoded.string_param).is_err());
    }
}
