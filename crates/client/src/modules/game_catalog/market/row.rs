use assets::gamedata::Variables;
use ui::layout::Node;

use super::Env;
use super::offer::MarketOffer;
use crate::content::localization::Params;
use crate::content::localization::fill;
use crate::imaging::item_overlay::Mark;

const USED_COLOR: &str = "0xcc0000";
const UNUSED_COLOR: &str = "0x1e9b39";
const ELLIPSIS: &str = "...";
const GUTTER: f32 = 2.0;
pub const IMAGE: &str = "item_image";

pub fn text_or(texts: &Variables, key: &str, fallback: &str) -> String {
    texts.get(key).filter(|t| t != key).unwrap_or_else(|| fallback.to_string())
}

pub fn text_with(texts: &Variables, key: &str, fallback: &str, name: &str, value: &str) -> String {
    match texts.get(key).filter(|t| t != key) {
        Some(raw) => fill(&raw, name, value),
        None => fallback.fill_param(name, value),
    }
}

pub fn time_left(texts: &Variables, minutes: i32) -> String {
    let total = minutes.max(1);
    let (hours, rest) = (total / 60, total % 60);
    let minutes = text_with(texts, "friendlytime.minutes", "%amount% min", "amount", &rest.to_string());
    let time = if hours > 0 {
        format!("{} {minutes}", text_with(texts, "friendlytime.hours", "%amount% h", "amount", &hours.to_string()))
    } else {
        minutes
    };
    text_with(texts, "catalog.marketplace.offer.time_left", "Time left: %time%", "time", &time)
}

pub fn set(row: &mut Node, name: &str, caption: impl Into<String>) {
    if let Some(n) = row.find_mut(name) {
        n.caption = caption.into();
    }
}

pub fn show(row: &mut Node, name: &str, visible: bool) {
    if let Some(n) = row.find_mut(name) {
        n.visible = visible;
    }
}

pub fn usage(row: &mut Node, offer: &MarketOffer, texts: &Variables) {
    let Some(n) = row.find_mut("item_usage_state") else { return };
    let usage = offer.item.usage();
    n.visible = usage.is_some();
    n.caption = match usage {
        Some(true) => texts.get("catalog.marketplace.offer.used").unwrap_or_default(),
        Some(false) => texts.get("catalog.marketplace.offer.unused").unwrap_or_default(),
        None => String::new(),
    };
    n.vars.insert("text_color".into(), if usage == Some(true) { USED_COLOR } else { UNUSED_COLOR }.into());
}

pub fn overlays(row: &mut Node, env: &Env, offer: &MarketOffer) {
    show(row, "unique_item_background_bitmap", offer.is_unique());
    let limited = offer.item.serial().filter(|(serial, _)| *serial > 0).map(|(serial, series)| Mark::Limited { serial, series });
    for (name, mark) in [("unique_item_overlay_widget", limited), ("rarity_item_overlay_widget", offer.item.rarity_level().map(Mark::Rarity))] {
        match &env.overlays {
            Some(overlays) => overlays.mark_named(row, name, mark),
            None => show(row, name, false),
        }
    }
}

pub fn image_slot(row: &mut Node, slot: &str) {
    if let Some(n) = row.find_mut(IMAGE) {
        n.name = slot.into();
    }
}

pub fn ellipsize(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Option<String> {
    if measure(text) <= width {
        return None;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let prefix = |n: usize| chars.get(n).map_or(text, |&(at, _)| &text[..at]);
    let fitting = (0..chars.len()).rev().find(|&i| GUTTER + measure(prefix(i + 1)) <= width).unwrap_or(0);
    let mut count = fitting;
    let mut out = text.to_string();
    while measure(&out) > width && count > 0 {
        count -= 1;
        out = format!("{}{ELLIPSIS}", prefix(count));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts() -> Variables {
        let mut v = Variables::default();
        v.set("friendlytime.minutes", "%amount% minutes");
        v.set("friendlytime.hours", "%amount% hours");
        v.set("catalog.marketplace.offer.time_left", "Left: %time%");
        v
    }

    #[test]
    fn time_left_joins_hours_and_minutes_with_a_one_minute_floor() {
        let t = texts();
        assert_eq!(time_left(&t, 125), "Left: 2 hours 5 minutes");
        assert_eq!(time_left(&t, 0), "Left: 1 minutes");
        assert_eq!(time_left(&Variables::default(), 61), "Time left: 1 h 1 min");
    }

    #[test]
    fn ellipsis_trims_from_the_last_fitting_character() {
        let measure = |s: &str| s.chars().count() as f32 * 5.0;
        assert_eq!(ellipsize("short", 40.0, measure), None);
        assert_eq!(ellipsize("abcdefghij", 40.0, measure).as_deref(), Some("abcde..."));
    }
}
