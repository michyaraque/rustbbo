use assets::gamedata::Variables;

const CREDITS: i32 = 7;
const DUCKET: i32 = 0;
const TREASURE: i32 = 3;
const DIAMONDS: i32 = 5;
const SILVER: i32 = 1000;
const EMERALD: i32 = 1001;
const SEASONAL: std::ops::RangeInclusive<i32> = 101..=105;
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

fn flag(vars: &Variables, key: &str) -> bool {
    vars.get(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
}

pub fn icon_style(kind: i32, big: bool, vars: &Variables) -> i32 {
    let pick = |large: i32, small: i32| if big { large } else { small };
    match kind {
        -1 | CREDITS => return pick(34, 35),
        DUCKET => return pick(32, 33),
        TREASURE => return pick(36, 37),
        DIAMONDS if flag(vars, "diamonds.enabled") => return pick(41, 42),
        DIAMONDS => return pick(53, 54),
        SILVER => return pick(56, 57),
        EMERALD => return pick(70, 71),
        _ => {}
    }
    if SEASONAL.contains(&kind) {
        let id = vars.get(&format!("seasonalcurrency.id.{kind}")).unwrap_or_default();
        if let Some((_, [small, large])) = SEASONAL_ICONS.iter().find(|(name, _)| *name == id) {
            return pick(*large, *small);
        }
    }
    let size = if big { "big" } else { "small" };
    vars.get(&format!("currencyiconstyle.{size}.{kind}")).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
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
        assert_eq!((icon_style(103, true, &vars), icon_style(103, false, &vars)), (38, 39));
        assert_eq!((icon_style(42, true, &vars), icon_style(42, false, &vars)), (91, 0));
    }
}
