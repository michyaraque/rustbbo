use proto::messages::{Badge, BadgesFragment, MAX_WORN_BADGES};

const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedBadge {
    pub badge: Badge,
    pub unseen: bool,
}

#[derive(Default)]
pub struct Badges {
    list: Vec<OwnedBadge>,
    worn: Vec<String>,
    fragments: Vec<Option<Vec<Badge>>>,
    pub loaded: bool,
    pub requested: bool,
    pub selected: Option<String>,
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

const COMMON_TAG: u32 = 0x777777;
const RARITY_KEYS: [&str; 7] =
    ["", "", "badge.rarity.rare", "badge.rarity.epic", "badge.rarity.mythical", "badge.rarity.legendary", "badge.rarity.unique"];
const RARITY_COLORS: [u32; 7] = [0, 0, 8780159, 6732543, 12809942, 14036772, 13406720];
const RARITY_DARKEN: [f32; 7] = [0.0, 0.0, 0.35, 0.2, 0.15, 0.1, 0.0];
pub const COMMON_KEY: &str = "badge.rarity.common";

pub fn rarity_key(rarity: i32) -> &'static str {
    RARITY_KEYS.get(rarity.max(0) as usize).copied().filter(|k| !k.is_empty()).unwrap_or(COMMON_KEY)
}

pub fn rarity_tag_color(rarity: i32) -> u32 {
    let index = rarity.max(0) as usize;
    let (Some(&color), Some(&darken)) = (RARITY_COLORS.get(index), RARITY_DARKEN.get(index)) else { return COMMON_TAG };
    if color == 0 {
        return COMMON_TAG;
    }
    let keep = 1.0 - darken;
    let channel = |shift: u32| ((((color >> shift) & 0xFF) as f32 * keep) as u32) << shift;
    channel(16) | channel(8) | channel(0)
}

fn fix_localization(text: &str) -> String {
    text.replace("${", "$").replace(['{', '}'], "$")
}

pub fn badge_name(texts: impl Fn(&str) -> Option<String>, code: &str) -> String {
    let (base, level) = split_level(code);
    let key = format!("badge_name_{code}");
    match texts(&key).or_else(|| texts(&format!("badge_name_{base}"))) {
        Some(name) => fix_localization(&name).replace("%roman%", roman(level)),
        None => key,
    }
}

pub fn badge_description(texts: impl Fn(&str) -> Option<String>, code: &str) -> String {
    let (base, level) = split_level(code);
    texts(&format!("badge_desc_{code}"))
        .or_else(|| texts(&format!("badge_desc_{base}")))
        .map(|d| fix_localization(&d).replace("%roman%", roman(level)).replace("%limit%", "0"))
        .unwrap_or_default()
}

impl Badges {
    pub fn add_fragment(&mut self, fragment: BadgesFragment) {
        let total = fragment.total.max(1) as usize;
        if self.fragments.len() != total {
            self.fragments = vec![None; total];
        }
        if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
            *slot = Some(fragment.badges);
        }
        if self.fragments.iter().all(Option::is_some) {
            let badges: Vec<Badge> = std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect();
            self.list = badges.into_iter().map(|badge| OwnedBadge { badge, unseen: false }).collect();
            self.worn.retain(|code| self.list.iter().any(|b| &b.badge.code == code));
            self.loaded = true;
            self.requested = false;
            self.force_selection();
        }
    }

    pub fn update(&mut self, badge: Badge, worn: bool, unseen: bool) {
        let code = badge.code.clone();
        match self.list.iter_mut().find(|b| b.badge.code == code) {
            Some(existing) => {
                existing.badge.owner_count = badge.owner_count;
                existing.badge.rarity = badge.rarity;
            }
            None if unseen => self.list.insert(0, OwnedBadge { badge, unseen }),
            None => self.list.push(OwnedBadge { badge, unseen }),
        }
        if worn && !self.is_worn(&code) {
            self.worn.push(code);
        }
        self.force_selection();
    }

    pub fn remove(&mut self, code: &str) {
        self.list.retain(|b| b.badge.code != code);
        self.worn.retain(|c| c != code);
        if self.selected.as_deref() == Some(code) {
            self.selected = None;
        }
        self.force_selection();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn is_worn(&self, code: &str) -> bool {
        self.worn.iter().any(|c| c == code)
    }

    pub fn worn(&self) -> impl Iterator<Item = &OwnedBadge> {
        self.worn.iter().filter_map(|code| self.list.iter().find(|b| &b.badge.code == code))
    }

    pub fn inactive(&self) -> impl Iterator<Item = &OwnedBadge> {
        self.list.iter().filter(|b| !self.is_worn(&b.badge.code))
    }

    pub fn get(&self, code: &str) -> Option<&OwnedBadge> {
        self.list.iter().find(|b| b.badge.code == code)
    }

    pub fn can_toggle(&self, code: &str) -> bool {
        self.is_worn(code) || self.worn.len() < MAX_WORN_BADGES
    }

    pub fn toggle(&mut self, code: &str) -> Option<Vec<String>> {
        if !self.can_toggle(code) || self.get(code).is_none() {
            return None;
        }
        if self.is_worn(code) {
            self.worn.retain(|c| c != code);
        } else {
            self.worn.push(code.to_string());
        }
        Some(self.worn.clone())
    }

    pub fn select(&mut self, code: &str) {
        if self.get(code).is_some() {
            self.selected = Some(code.to_string());
        }
    }

    fn force_selection(&mut self) {
        if self.selected.as_deref().is_some_and(|c| self.get(c).is_some()) {
            return;
        }
        let first = self.inactive().next().or_else(|| self.worn().next()).map(|b| b.badge.code.clone());
        self.selected = first;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn badge(id: i32, code: &str) -> Badge {
        Badge { id, code: code.into(), owner_count: 0, rarity: 0 }
    }

    #[test]
    fn badge_levels_and_numerals() {
        assert_eq!(split_level("ACH_Login12"), ("ACH_Login", 12));
        assert_eq!(split_level("ADM"), ("ADM", 1));
        assert_eq!(split_level("123"), ("123", 1));
        assert_eq!((roman(4), roman(10), roman(11)), ("IV", "X", ""));
        assert_eq!((rarity_key(0), rarity_key(1), rarity_key(3)), (COMMON_KEY, COMMON_KEY, "badge.rarity.epic"));
        assert_eq!((rarity_tag_color(0), rarity_tag_color(6)), (0x777777, 13406720));
        assert_eq!(
            rarity_tag_color(2),
            (((0x85 as f32 * 0.65) as u32) << 16) | (((0xF9 as f32 * 0.65) as u32) << 8) | (0x7F as f32 * 0.65) as u32
        );
    }

    #[test]
    fn badge_texts_fall_back_to_the_base_code() {
        let texts = |k: &str| match k {
            "badge_name_ACH_Login" => Some("Login %roman%".to_string()),
            "badge_desc_ADM" => Some("Staff {x}".to_string()),
            _ => None,
        };
        assert_eq!(badge_name(texts, "ACH_Login3"), "Login III");
        assert_eq!(badge_name(texts, "XYZ"), "badge_name_XYZ");
        assert_eq!(badge_description(texts, "ADM"), "Staff $x$");
        assert_eq!(badge_description(texts, "XYZ"), "");
    }

    #[test]
    fn fragments_load_then_wearing_is_capped() {
        let mut model = Badges::default();
        model.add_fragment(BadgesFragment { total: 2, index: 1, badges: vec![badge(2, "B")] });
        assert!(!model.loaded);
        model.add_fragment(BadgesFragment { total: 2, index: 0, badges: vec![badge(1, "A")] });
        assert!(model.loaded);
        assert_eq!(model.selected.as_deref(), Some("A"));
        for (i, code) in ["C", "D", "E", "F"].into_iter().enumerate() {
            model.update(badge(10 + i as i32, code), false, false);
        }
        model.update(badge(20, "NEW"), false, true);
        assert_eq!(model.inactive().next().map(|b| b.badge.code.as_str()), Some("NEW"));
        for code in ["A", "B", "C", "D", "E"] {
            assert!(model.toggle(code).is_some());
        }
        assert!(!model.can_toggle("F") && model.toggle("F").is_none());
        assert_eq!(model.toggle("B"), Some(vec!["A".into(), "C".into(), "D".into(), "E".into()]));
        let worn: Vec<&str> = model.worn().map(|b| b.badge.code.as_str()).collect();
        assert_eq!(worn, ["A", "C", "D", "E"]);
        model.remove("A");
        assert!(!model.is_worn("A"));
    }
}
