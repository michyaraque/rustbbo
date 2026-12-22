use ahash::AHashMap;
use proto::messages::BadgePointLimit;
use ui::window::Window;

use crate::content::localization::Params;

const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
const UNCOMMON: i32 = 1;
const RARE: i32 = 2;
const VERY_RARE: i32 = 3;
const MYTHICAL: i32 = 4;
const LEGENDARY: i32 = 5;
const UNIQUE: i32 = 6;
const COMMON_KEY: &str = "badge.rarity.common";
const COMMON_TAG: u32 = 7829367;
const OWNER_COUNT_CAP: i32 = 1000;
const DETAILS_PADDING: i32 = 6;
const RARITY_TEXT_COLOR: &str = "0xffffff";
pub const UNCOMMON_ENABLED: &str = "badge_rarity.uncommon";
const UNCOMMON_GLOW_COLOR: u32 = 11759111;
pub const RARITY_BADGE: &str = "badge.rarity.badge";
pub const OWNER_COUNT: &str = "badge.owner_count";

#[derive(Debug, Clone, Default)]
pub struct PointLimits(AHashMap<String, i32>);

impl PointLimits {
    pub fn learn(&mut self, limits: Vec<BadgePointLimit>) {
        self.0.extend(limits.into_iter().map(|limit| (limit.code, limit.limit)));
    }

    pub fn of(&self, code: &str) -> i32 {
        self.0.get(code).copied().unwrap_or(0)
    }
}

pub fn split_level(code: &str) -> (&str, u32) {
    let digits = code.len() - code.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (base, level) = code.split_at(code.len() - digits);
    match level.parse() {
        Ok(level) if !base.is_empty() => (base, level),
        _ => (code, 1),
    }
}

pub fn roman(level: u32) -> &'static str {
    ROMAN.get(level.saturating_sub(1) as usize).copied().unwrap_or("")
}

fn fix_localization(text: &str) -> String {
    text.replace("${", "$").replace(['{', '}'], "$")
}

pub fn badge_name(texts: impl Fn(&str) -> Option<String>, code: &str) -> String {
    let (base, level) = split_level(code);
    let key = format!("badge_name_{code}");
    match texts(&key).or_else(|| texts(&format!("badge_name_{base}"))) {
        Some(name) => fix_localization(&name).fill_param("roman", roman(level)),
        None => key,
    }
}

pub fn badge_description(texts: impl Fn(&str) -> Option<String>, limits: &PointLimits, code: &str) -> String {
    let (base, level) = split_level(code);
    texts(&format!("badge_desc_{code}"))
        .or_else(|| texts(&format!("badge_desc_{base}")))
        .map(|d| fix_localization(&d).fill_param("roman", roman(level)).fill_param("limit", &limits.of(code).to_string()))
        .unwrap_or_default()
}

pub fn is_standalone_tier(rarity: i32, uncommon: bool) -> bool {
    rarity >= RARE || (uncommon && rarity == UNCOMMON)
}

pub fn localization_key(rarity: i32, uncommon: bool) -> &'static str {
    match rarity {
        UNCOMMON if uncommon => "badge.rarity.uncommon",
        RARE => "badge.rarity.rare",
        VERY_RARE => "badge.rarity.epic",
        MYTHICAL => "badge.rarity.mythical",
        LEGENDARY => "badge.rarity.legendary",
        UNIQUE => "badge.rarity.unique",
        _ => "",
    }
}

pub fn rarity_label_key(rarity: i32, uncommon: bool) -> &'static str {
    if is_standalone_tier(rarity, uncommon) { localization_key(rarity, uncommon) } else { COMMON_KEY }
}

pub fn display_color(rarity: i32, uncommon: bool) -> u32 {
    match rarity {
        UNCOMMON if uncommon => 16758605,
        RARE => 8780159,
        VERY_RARE => 6732543,
        MYTHICAL => 12809942,
        LEGENDARY => 14036772,
        UNIQUE => 13406720,
        _ => 0,
    }
}

fn darken(color: u32, amount: f64) -> u32 {
    let keep = 1.0 - amount;
    let channel = |shift: u32| ((((color >> shift) & 0xFF) as f64 * keep).trunc() as u32) << shift;
    channel(16) | channel(8) | channel(0)
}

pub fn glow_color(rarity: i32, uncommon: bool) -> Option<u32> {
    match rarity {
        _ if !is_standalone_tier(rarity, uncommon) => None,
        UNCOMMON => Some(UNCOMMON_GLOW_COLOR),
        _ => Some(display_color(rarity, uncommon)),
    }
}

pub fn rarity_tag_color(rarity: i32, uncommon: bool) -> u32 {
    let color = display_color(rarity, uncommon);
    match rarity {
        0 => COMMON_TAG,
        UNCOMMON if !uncommon => COMMON_TAG,
        RARE => darken(color, 0.35),
        VERY_RARE => darken(color, 0.2),
        MYTHICAL => darken(color, 0.15),
        LEGENDARY => darken(color, 0.1),
        _ => color,
    }
}

pub fn shows_owner_count(count: i32) -> bool {
    count > 0 && count < OWNER_COUNT_CAP
}

pub fn format_owner_count(count: i32) -> String {
    if count >= OWNER_COUNT_CAP { format!("{OWNER_COUNT_CAP}+") } else { count.to_string() }
}

pub struct Rarity {
    pub label: String,
    pub color: u32,
}

pub struct Details {
    pub name: String,
    pub description: String,
    pub rarity: Option<Rarity>,
    pub owners: Option<String>,
}

pub fn fill_details(window: &mut Window, details: &Details) {
    window.root.rect.x = 0;
    window.root.rect.y = 0;
    window.caption("name", details.name.clone());
    window.show("description", !details.description.is_empty());
    window.caption("description", details.description.clone());
    window.show("rarity_tag", details.rarity.is_some());
    window.caption("rarity_border", "");
    window.caption("rarity", "");
    if let Some(rarity) = details.rarity.as_ref() {
        window.caption("rarity_border", rarity.label.clone());
        if let Some(node) = window.node_mut("rarity") {
            node.caption = rarity.label.clone();
            node.vars.insert("text_color".into(), RARITY_TEXT_COLOR.into());
        }
        if let Some(tag) = window.node_mut("rarity_tag") {
            tag.color = Some(rarity.color);
        }
    }
    window.show("owner_count", details.owners.is_some());
    window.caption("owner_count", details.owners.clone().unwrap_or_default());
}

pub fn fit_details(window: &mut Window) {
    window.arrange();
    let Some(list) = window.root.find("details_list").map(|l| l.rect) else { return };
    window.root.rect.h = list.y + list.h + DETAILS_PADDING;
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_levels_and_numerals() {
        assert_eq!(split_level("ACH_Login12"), ("ACH_Login", 12));
        assert_eq!(split_level("ADM"), ("ADM", 1));
        assert_eq!(split_level("123"), ("123", 1));
        assert_eq!((roman(4), roman(10), roman(11)), ("IV", "X", ""));
    }

    #[test]
    fn badge_texts_fall_back_to_the_base_code() {
        let texts = |k: &str| match k {
            "badge_name_ACH_Login" => Some("Login %roman%".to_string()),
            "badge_desc_ADM" => Some("Staff {x}".to_string()),
            "badge_desc_ACH_Online" => Some("Stay for %limit% minutes".to_string()),
            _ => None,
        };
        assert_eq!(badge_name(texts, "ACH_Login3"), "Login III");
        assert_eq!(badge_name(texts, "XYZ"), "badge_name_XYZ");
        let mut limits = PointLimits::default();
        limits.learn(vec![BadgePointLimit { code: "ACH_Online9".into(), limit: 720 }]);
        assert_eq!(badge_description(texts, &limits, "ADM"), "Staff $x$");
        assert_eq!(badge_description(texts, &limits, "XYZ"), "");
        assert_eq!(badge_description(texts, &limits, "ACH_Online9"), "Stay for 720 minutes");
        assert_eq!(badge_description(texts, &limits, "ACH_Online2"), "Stay for 0 minutes");
    }

    #[test]
    fn rarity_follows_the_reference_tiers_and_the_uncommon_flag() {
        assert_eq!(
            (rarity_label_key(0, false), rarity_label_key(1, false), rarity_label_key(3, false)),
            (COMMON_KEY, COMMON_KEY, "badge.rarity.epic")
        );
        assert_eq!(rarity_label_key(1, true), "badge.rarity.uncommon");
        assert_eq!((rarity_tag_color(0, false), rarity_tag_color(1, false), rarity_tag_color(6, false)), (0x777777, 0x777777, 13406720));
        assert_eq!(rarity_tag_color(1, true), 16758605);
        assert_eq!(
            rarity_tag_color(2, false),
            (((0x85 as f64 * 0.65) as u32) << 16) | (((0xF9 as f64 * 0.65) as u32) << 8) | (0x7F as f64 * 0.65) as u32
        );
        assert!(shows_owner_count(250) && !shows_owner_count(0) && !shows_owner_count(1000));
        assert_eq!(format_owner_count(1500), "1000+");
    }
}
