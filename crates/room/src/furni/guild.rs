use proto::messages::StuffValues;

pub const DEFAULT_COLOR_1: u32 = 0xEE_EE_EE;
pub const DEFAULT_COLOR_2: u32 = 0x4B_4B_4B;

const GUILD_ID: usize = 1;
const BADGE_CODE: usize = 2;
const COLOR_1: usize = 3;
const COLOR_2: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuildData {
    pub id: i32,
    pub badge: Box<str>,
    pub color1: u32,
    pub color2: u32,
}

impl Default for GuildData {
    fn default() -> Self {
        Self { id: 0, badge: Box::default(), color1: DEFAULT_COLOR_1, color2: DEFAULT_COLOR_2 }
    }
}

impl GuildData {
    pub fn from_values(values: &StuffValues) -> Self {
        let StuffValues::Strings(values) = values else {
            return Self::default();
        };
        let value = |index: usize| values.get(index).map(String::as_str).unwrap_or("");
        Self {
            id: parse_int(value(GUILD_ID), 10).map_or(0, |id| id as i32),
            badge: value(BADGE_CODE).into(),
            color1: parse_int(value(COLOR_1), 16).unwrap_or(DEFAULT_COLOR_1),
            color2: parse_int(value(COLOR_2), 16).unwrap_or(DEFAULT_COLOR_2),
        }
    }
}

fn parse_int(value: &str, radix: u32) -> Option<u32> {
    let value = value.trim_start();
    let digits = value.chars().take_while(|c| c.is_digit(radix)).count();
    (digits > 0).then(|| u32::from_str_radix(&value[..digits], radix).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guild_values_fall_back_to_the_reference_defaults() {
        assert_eq!(GuildData::from_values(&StuffValues::Legacy), GuildData::default());
        let data = GuildData::from_values(&StuffValues::Strings(vec![
            "0".into(),
            "7".into(),
            "b01014s01024".into(),
            "FFD601".into(),
            "E8E8E8".into(),
        ]));
        assert_eq!(
            (data.id, &*data.badge, data.color1, data.color2),
            (7, "b01014s01024", 0xFFD601, 0xE8E8E8)
        );
        let defaults = GuildData::from_values(&StuffValues::Strings(vec![]));
        assert_eq!((defaults.color1, defaults.color2), (DEFAULT_COLOR_1, DEFAULT_COLOR_2));
        let prefixed = GuildData::from_values(&StuffValues::Strings(vec![
            "0".into(),
            "7x".into(),
            "b01014s01024".into(),
            "FFD601zz".into(),
            "zz".into(),
        ]));
        assert_eq!((prefixed.id, prefixed.color1, prefixed.color2), (7, 0xFFD601, DEFAULT_COLOR_2));
    }
}
