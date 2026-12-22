use assets::gamedata::Variables;
use proto::messages::BadgeInfo;

use super::card::{Card, Engraving, Metal};
use crate::content::localization::fill;
use crate::session::badges::{
    PointLimits,
    OWNER_COUNT, RARITY_BADGE, badge_description, badge_name, display_color, format_owner_count, is_standalone_tier, rarity_label_key,
    shows_owner_count,
};

const DISPLAY_TITLE: &str = "widget.furni.badge_display.title";
const DISPLAY_TITLE_DEFAULT: &str = "Badge Display";
const RARITY_BADGE_DEFAULT: &str = "%rarity% badge";
const OWNER_COUNT_DEFAULT: &str = "Owned by %count% users";
const UNCOMMON: i32 = 1;
const RARE: i32 = 2;
const VERY_RARE: i32 = 3;
const MYTHICAL: i32 = 4;
const LEGENDARY: i32 = 5;
const UNIQUE: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    BadgeDisplay,
    Resolution,
}

impl Source {
    fn text_key(self) -> &'static str {
        match self {
            Self::BadgeDisplay => "badge.display.engraving.text",
            Self::Resolution => "resolution.engraving.text",
        }
    }
}

pub fn engraving(texts: &Variables, limits: &PointLimits, source: Source, values: &[String]) -> Option<(String, Engraving)> {
    let value = |index: usize| values.get(index).cloned().unwrap_or_default();
    let code = values.get(1)?.clone();
    let name = badge_name(|key| texts.get(key), &code);
    let description = format!("\r\n{}", badge_description(|key| texts.get(key), limits, &code));
    let text = texts.get(source.text_key()).unwrap_or_else(|| "%badgename%".into());
    let message = fill(&fill(&text, "badgename", &name), "badgedesc", &description);
    Some((code, Engraving { name: value(2), date: value(3), message }))
}

fn channels(color: u32, change: impl Fn(u32, u32) -> u32) -> u32 {
    [16, 8, 0].into_iter().map(|shift| change((color >> shift) & 0xFF, shift) << shift).sum()
}

fn lighten(color: u32, amount: f64) -> u32 {
    channels(color, |channel, _| channel + (f64::from(255 - channel) * amount) as u32)
}

fn multiply(a: u32, b: u32) -> u32 {
    channels(a, |channel, shift| channel * ((b >> shift) & 0xFF) / 255)
}

fn lightening(rarity: i32) -> f64 {
    match rarity {
        UNCOMMON => 0.25,
        RARE => 0.3,
        VERY_RARE => 0.35,
        MYTHICAL => 0.4,
        LEGENDARY => 0.45,
        _ => 0.0,
    }
}

fn message(texts: &Variables, engraved: &str, info: &BadgeInfo, uncommon: bool) -> String {
    let label = rarity_label_key(info.rarity, uncommon);
    let rarity = texts.get(label).unwrap_or_else(|| label.into());
    let mut out = String::new();
    if !engraved.is_empty() {
        out.push_str(engraved);
        out.push_str("\n\n\n");
    }
    out.push_str(&fill(&texts.get(RARITY_BADGE).unwrap_or_else(|| RARITY_BADGE_DEFAULT.into()), "rarity", &rarity));
    if shows_owner_count(info.owner_count) {
        let owners = texts.get(OWNER_COUNT).unwrap_or_else(|| OWNER_COUNT_DEFAULT.into());
        out.push_str(" - ");
        out.push_str(&fill(&owners, "count", &format_owner_count(info.owner_count)));
    }
    out
}

pub fn display_card(texts: &Variables, engraving: Engraving, info: &BadgeInfo, uncommon: bool) -> Card {
    let engraving = Engraving { message: message(texts, &engraving.message, info, uncommon), ..engraving };
    let metal = if info.rarity == UNIQUE { Metal::Gold } else { Metal::Silver };
    let title = texts.get(DISPLAY_TITLE).unwrap_or_else(|| DISPLAY_TITLE_DEFAULT.into());
    let card = Card::new(engraving, title, metal);
    if info.rarity == UNIQUE || !is_standalone_tier(info.rarity, uncommon) {
        return card;
    }
    let tint = lighten(display_color(info.rarity, uncommon), lightening(info.rarity));
    Card { header: multiply(card.header, tint), tint, ..card }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts() -> Variables {
        Variables::parse(
            "badge_name_ABC=Explorer\nbadge_desc_ABC=Found it\nbadge.display.engraving.text=%badgename%%badgedesc%\nbadge.rarity.rare=Rare\nbadge.rarity.badge=%rarity% badge\nbadge.owner_count=Owned by %count% users",
        )
    }

    fn values() -> Vec<String> {
        ["0", "ABC", "Alma", "1-2-2026"].map(String::from).to_vec()
    }

    #[test]
    fn badge_displays_are_engraved_with_the_badge_and_its_owner() {
        let (code, engraving) = engraving(&texts(), &PointLimits::default(), Source::BadgeDisplay, &values()).unwrap();
        assert_eq!((code.as_str(), engraving.name.as_str(), engraving.date.as_str()), ("ABC", "Alma", "1-2-2026"));
        assert_eq!(engraving.message, "Explorer\r\nFound it");
        assert_eq!(super::engraving(&texts(), &PointLimits::default(), Source::Resolution, &[]), None);
    }

    #[test]
    fn rarer_badges_tint_the_silver_card_and_unique_ones_are_gold() {
        let (_, engraving) = engraving(&texts(), &PointLimits::default(), Source::BadgeDisplay, &values()).unwrap();
        let info = |rarity, owner_count| BadgeInfo { id: 1, code: "ABC".into(), owner_count, rarity };
        let rare = display_card(&texts(), engraving.clone(), &info(RARE, 12), false);
        assert_eq!(rare.engraving.message, "Explorer\r\nFound it\n\n\nRare badge - Owned by 12 users");
        assert_eq!((rare.metal, rare.tint), (Metal::Silver, 0xA9FAA5));
        assert_eq!(rare.header, multiply(Metal::Silver.header_color(), rare.tint));
        let common = display_card(&texts(), engraving.clone(), &info(UNCOMMON, 0), false);
        assert_eq!((common.tint, common.header), (0xFFFFFF, Metal::Silver.header_color()));
        assert_eq!(display_card(&texts(), engraving, &info(UNIQUE, 1), false).metal, Metal::Gold);
    }
}
