use std::sync::Arc;

use assets::gamedata::{Gamedata, Variables};

pub const CREDITS: i32 = 7;
pub const DUCKET: i32 = 0;
pub const TREASURE: i32 = 3;
pub const DIAMONDS: i32 = 5;
pub const SILVER: i32 = 1000;
pub const EMERALD: i32 = 1001;
const SEASONAL: std::ops::RangeInclusive<i32> = 101..=105;
const DIAMONDS_ENABLED: &str = "diamonds.enabled";
const SEASONAL_ICONS: [(&str, [i32; 2]); 21] = [
    ("snowflakes", [88, 27]),
    ("horseshoes", [31, 30]),
    ("nuts", [39, 38]),
    ("stars", [45, 44]),
    ("clouds", [46, 47]),
    ("plain_pumpkins", [49, 50]),
    ("seashells", [55, 55]),
    ("flowers", [59, 58]),
    ("candy", [61, 60]),
    ("popsicles", [63, 62]),
    ("golden_fishes", [65, 64]),
    ("balloons", [67, 66]),
    ("pumpkins", [69, 68]),
    ("easter_eggs", [73, 72]),
    ("truffles", [75, 74]),
    ("blue_balloons", [77, 76]),
    ("mushrooms", [79, 78]),
    ("acorn", [81, 80]),
    ("coconuts", [83, 82]),
    ("cards", [85, 84]),
    ("letter", [87, 86]),
];

pub fn flag(vars: &Variables, key: &str) -> bool {
    vars.get(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
}

pub fn diamonds_enabled(vars: &Variables) -> bool {
    flag(vars, DIAMONDS_ENABLED)
}

pub fn is_seasonal(kind: i32) -> bool {
    SEASONAL.contains(&kind)
}

pub fn hex_to_uint(value: &str) -> u32 {
    let value = value.strip_prefix('#').unwrap_or(value);
    let value = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")).unwrap_or(value);
    let digits = value.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(value.len());
    u64::from_str_radix(&value[..digits], 16).map_or(0, |v| v as u32)
}

pub fn icon_style(kind: i32, big: bool, vars: &Variables) -> i32 {
    let pick = |large: i32, small: i32| if big { large } else { small };
    match kind {
        -1 | CREDITS => return pick(34, 35),
        DUCKET => return pick(32, 33),
        TREASURE => return pick(36, 37),
        DIAMONDS if diamonds_enabled(vars) => return pick(41, 42),
        DIAMONDS => return pick(53, 54),
        SILVER => return pick(56, 57),
        EMERALD => return pick(70, 71),
        _ => {}
    }
    if is_seasonal(kind) {
        let id = vars.get(&format!("seasonalcurrency.id.{kind}")).unwrap_or_default();
        if let Some((_, [small, large])) = SEASONAL_ICONS.iter().find(|(name, _)| *name == id) {
            return pick(*large, *small);
        }
    }
    let size = if big { "big" } else { "small" };
    vars.get(&format!("currencyiconstyle.{size}.{kind}")).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

pub fn name(kind: i32, gamedata: &Gamedata) -> String {
    let key = gamedata.variables.get(&format!("activitypoint.name.{kind}")).unwrap_or_default();
    gamedata.texts.get(&key).unwrap_or(key)
}

pub struct SeasonalColors {
    pub background: u32,
    pub text: u32,
}

pub fn seasonal_colors(kind: i32, vars: &Variables) -> SeasonalColors {
    let id = vars.get(&format!("seasonalcurrency.id.{kind}")).unwrap_or_default();
    let preset = vars.get(&format!("seasonalcurrency.{id}.color")).unwrap_or_default();
    let color = |part: &str| hex_to_uint(&vars.get(&format!("seasonalcurrency.preset.{preset}.{part}")).unwrap_or_default());
    SeasonalColors { background: color("border"), text: color("font") }
}

#[derive(Clone, Default)]
pub struct CurrencyIcons {
    gamedata: Option<Arc<Gamedata>>,
}

impl CurrencyIcons {
    pub fn new(gamedata: Arc<Gamedata>) -> Self {
        Self { gamedata: Some(gamedata) }
    }

    pub fn style(&self, kind: i32, big: bool) -> i32 {
        match &self.gamedata {
            Some(g) => icon_style(kind, big, &g.variables),
            None => icon_style(kind, big, &Variables::default()),
        }
    }

    pub fn seasonal_price_color(&self, kind: i32) -> Option<u32> {
        let vars = &self.gamedata.as_ref()?.variables;
        let id = vars.get(&format!("seasonalcurrency.id.{kind}")).filter(|id| !id.is_empty())?;
        vars.get(&format!("seasonalcurrency.{id}.color")).filter(|c| !c.is_empty())?;
        Some(seasonal_colors(kind, vars).background)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_follow_the_activity_point_type() {
        let vars = Variables::parse("seasonalcurrency.id.103=nuts\ncurrencyiconstyle.big.42=91\ndiamonds.enabled=false");
        assert_eq!((icon_style(0, true, &vars), icon_style(-1, false, &vars)), (32, 35));
        assert_eq!(icon_style(5, true, &vars), 53);
        assert_eq!(icon_style(5, true, &Variables::parse("diamonds.enabled=1")), 41);
        assert_eq!(icon_style(5, false, &Variables::parse("diamonds.enabled=true")), 42);
        assert_eq!((icon_style(103, true, &vars), icon_style(103, false, &vars)), (38, 39));
        assert_eq!((icon_style(42, true, &vars), icon_style(42, false, &vars)), (91, 0));
    }

    #[test]
    fn seasonal_colors_come_from_the_preset() {
        let vars = Variables::parse(
            "seasonalcurrency.id.101=stars\nseasonalcurrency.stars.color=gold\nseasonalcurrency.preset.gold.border=#a07d2d\nseasonalcurrency.preset.gold.font=ffffff",
        );
        let colors = seasonal_colors(101, &vars);
        assert_eq!((colors.background, colors.text), (0xA07D2D, 0xFFFFFF));
        assert_eq!(seasonal_colors(102, &vars).background, 0);
        assert_eq!(hex_to_uint("0x1f"), 0x1F);
        assert!(is_seasonal(105) && !is_seasonal(5));
    }
}
