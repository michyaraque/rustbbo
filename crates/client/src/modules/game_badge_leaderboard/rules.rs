use proto::messages::BadgeLeaderboardKind as Kind;

pub const LINK_ID: &str = "badge_leaderboard";
pub const DEFAULT_RARITY: i32 = -1;
pub const DEFAULT_PAGE: i32 = 0;
pub const PAGE_SIZE: i32 = 10;

pub const UNCOMMON: i32 = 1;
pub const RARE: i32 = 2;
pub const VERY_RARE: i32 = 3;
pub const MYTHICAL: i32 = 4;
pub const LEGENDARY: i32 = 5;
pub const UNIQUE: i32 = 6;
const BASE_RARITIES: [i32; 5] = [RARE, VERY_RARE, MYTHICAL, LEGENDARY, UNIQUE];

const FRAME_TOTAL_BADGES: i32 = 10000;
const FRAME_ACHIEVEMENT_LEVEL: i32 = 10001;
const FRAME_RARE: i32 = 10002;
const FRAME_VERY_RARE: i32 = 10003;
const FRAME_MYTHICAL: i32 = 10004;
const FRAME_LEGENDARY: i32 = 10005;
const FRAME_UNIQUE: i32 = 10006;
const FRAME_UNCOMMON: i32 = 10007;

const DEFAULT_RANK_BORDER: u32 = 6521514;
const FIRST_RANK_BORDER: u32 = 13938487;
const SECOND_RANK_BORDER: u32 = 12632256;
const THIRD_RANK_BORDER: u32 = 13467442;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub kind: Kind,
    pub rarity: i32,
    pub page: i32,
}

fn link_int(parts: &[&str], index: usize, default: i32) -> i32 {
    let Some(value) = parts.get(index).filter(|v| !v.is_empty()) else { return default };
    match value.trim().parse::<f64>() {
        Ok(n) if !n.is_nan() => n.trunc() as i32,
        _ => default,
    }
}

pub fn parse_link(link: &str) -> Option<Request> {
    let parts: Vec<&str> = link.split('/').collect();
    if parts.first() != Some(&LINK_ID) {
        return None;
    }
    Some(Request {
        kind: Kind::from_wire(link_int(&parts, 1, Kind::TotalBadges.to_wire())),
        rarity: link_int(&parts, 2, DEFAULT_RARITY),
        page: link_int(&parts, 3, DEFAULT_PAGE),
    })
}

pub fn rarities(uncommon: bool) -> Vec<i32> {
    let mut list = BASE_RARITIES.to_vec();
    if uncommon {
        list.insert(0, UNCOMMON);
    }
    list
}

pub fn normalize(request: Request, uncommon: bool) -> Request {
    let kind = match request.kind {
        Kind::AchievementLevel => Kind::AchievementLevel,
        Kind::BadgesByRarity if rarities(uncommon).contains(&request.rarity) => Kind::BadgesByRarity,
        _ => Kind::TotalBadges,
    };
    let rarity = if kind == Kind::BadgesByRarity { request.rarity } else { DEFAULT_RARITY };
    Request { kind, rarity, page: request.page.max(0) }
}

pub fn dropdown_index(kind: Kind, rarity: i32, uncommon: bool) -> usize {
    match kind {
        Kind::TotalBadges => 0,
        Kind::AchievementLevel => 1,
        _ => rarities(uncommon).iter().position(|&r| r == rarity).map_or(0, |i| i + 2),
    }
}

pub fn from_dropdown(index: usize, uncommon: bool) -> (Kind, i32) {
    let list = rarities(uncommon);
    let kind = match index {
        0 => Kind::TotalBadges,
        1 => Kind::AchievementLevel,
        _ => Kind::BadgesByRarity,
    };
    let rarity = if index <= 1 || index > list.len() + 1 { DEFAULT_RARITY } else { list[index - 2] };
    (kind, rarity)
}

pub fn rarity_key(rarity: i32, uncommon: bool) -> &'static str {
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

pub fn info_key(kind: Kind, rarity: i32) -> &'static str {
    match kind {
        Kind::BadgesByRarity => match rarity {
            UNCOMMON => "badge_leaderboard.info.rarity.uncommon",
            RARE => "badge_leaderboard.info.rarity.rare",
            VERY_RARE => "badge_leaderboard.info.rarity.epic",
            MYTHICAL => "badge_leaderboard.info.rarity.mythical",
            LEGENDARY => "badge_leaderboard.info.rarity.legendary",
            UNIQUE => "badge_leaderboard.info.rarity.unique",
            _ => "badge_leaderboard.info.total_badges",
        },
        Kind::AchievementLevel => "badge_leaderboard.info.achievement_level",
        _ => "badge_leaderboard.info.total_badges",
    }
}

fn rarity_asset(rarity: i32) -> &'static str {
    match rarity {
        UNCOMMON => "badge_rarity_badges_emblem_uncommon",
        RARE => "badge_rarity_badges_emblem_rare",
        VERY_RARE => "badge_rarity_badges_emblem_very_rare",
        MYTHICAL => "badge_rarity_badges_emblem_mythical",
        LEGENDARY => "badge_rarity_badges_emblem_legendary",
        UNIQUE => "badge_rarity_badges_emblem_unique",
        _ => "badge_rarity_badges_emblem",
    }
}

pub fn row_asset(kind: Kind, rarity: i32) -> String {
    match kind {
        Kind::BadgesByRarity => rarity_asset(rarity).to_string(),
        Kind::AchievementLevel => "badges_emblem_achievement".to_string(),
        _ => "badge_rarity_badges_emblem".to_string(),
    }
}

pub fn header_asset(kind: Kind, rarity: i32) -> String {
    match kind {
        Kind::BadgesByRarity => format!("{}_extended", rarity_asset(rarity)),
        Kind::AchievementLevel => "badges_emblem_achievement_extended".to_string(),
        _ => "badge_rarity_badges_emblem".to_string(),
    }
}

pub fn header_offset(kind: Kind, rarity: i32) -> i32 {
    match kind {
        Kind::TotalBadges => -9,
        Kind::BadgesByRarity if rarity == UNCOMMON => -9,
        Kind::AchievementLevel => -7,
        _ => 0,
    }
}

pub fn frame_style(kind: Kind, rarity: i32) -> i32 {
    match (kind, rarity) {
        (Kind::BadgesByRarity, UNCOMMON) => FRAME_UNCOMMON,
        (Kind::BadgesByRarity, RARE) => FRAME_RARE,
        (Kind::BadgesByRarity, VERY_RARE) => FRAME_VERY_RARE,
        (Kind::BadgesByRarity, MYTHICAL) => FRAME_MYTHICAL,
        (Kind::BadgesByRarity, LEGENDARY) => FRAME_LEGENDARY,
        (Kind::BadgesByRarity, UNIQUE) => FRAME_UNIQUE,
        (Kind::AchievementLevel, _) => FRAME_ACHIEVEMENT_LEVEL,
        _ => FRAME_TOTAL_BADGES,
    }
}

pub fn rank_text(rank: i32) -> String {
    if rank < 0 { "--".to_string() } else { rank.to_string() }
}

pub fn rank_border(rank: i32) -> u32 {
    match rank {
        1 => FIRST_RANK_BORDER,
        2 => SECOND_RANK_BORDER,
        3 => THIRD_RANK_BORDER,
        _ => DEFAULT_RANK_BORDER,
    }
}

pub fn can_go_next(page: i32, total_entries: Option<i32>) -> bool {
    total_entries.is_some_and(|total| (page + 1) * PAGE_SIZE < total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_fall_back_to_defaults_per_part() {
        assert_eq!(parse_link("badge_leaderboard/1/4/2"), Some(Request { kind: Kind::BadgesByRarity, rarity: 4, page: 2 }));
        assert_eq!(parse_link("badge_leaderboard"), Some(Request { kind: Kind::TotalBadges, rarity: -1, page: 0 }));
        assert_eq!(parse_link("badge_leaderboard/x//3.9"), Some(Request { kind: Kind::TotalBadges, rarity: -1, page: 3 }));
        assert_eq!(parse_link("navigator/goto/1"), None);
    }

    #[test]
    fn unsupported_rarities_fall_back_to_total_badges() {
        let uncommon = Request { kind: Kind::BadgesByRarity, rarity: UNCOMMON, page: -2 };
        assert_eq!(normalize(uncommon, false), Request { kind: Kind::TotalBadges, rarity: -1, page: 0 });
        assert_eq!(normalize(uncommon, true), Request { kind: Kind::BadgesByRarity, rarity: UNCOMMON, page: 0 });
        let level = Request { kind: Kind::AchievementLevel, rarity: RARE, page: 1 };
        assert_eq!(normalize(level, false), Request { kind: Kind::AchievementLevel, rarity: -1, page: 1 });
    }

    #[test]
    fn dropdown_indices_map_both_ways() {
        assert_eq!(dropdown_index(Kind::BadgesByRarity, MYTHICAL, false), 4);
        assert_eq!(dropdown_index(Kind::BadgesByRarity, MYTHICAL, true), 5);
        assert_eq!(from_dropdown(4, false), (Kind::BadgesByRarity, MYTHICAL));
        assert_eq!(from_dropdown(1, true), (Kind::AchievementLevel, -1));
        assert_eq!(from_dropdown(9, false), (Kind::BadgesByRarity, -1));
    }

    #[test]
    fn chrome_follows_the_kind_and_rarity() {
        assert_eq!(frame_style(Kind::BadgesByRarity, UNIQUE), 10006);
        assert_eq!(frame_style(Kind::BadgesByRarity, 0), 10000);
        assert_eq!(header_asset(Kind::BadgesByRarity, VERY_RARE), "badge_rarity_badges_emblem_very_rare_extended");
        assert_eq!(header_asset(Kind::TotalBadges, -1), "badge_rarity_badges_emblem");
        assert_eq!((header_offset(Kind::TotalBadges, -1), header_offset(Kind::AchievementLevel, -1)), (-9, -7));
        assert_eq!(rank_text(-1), "--");
        assert_eq!(rank_border(2), 12632256);
        assert!(can_go_next(0, Some(11)) && !can_go_next(1, Some(20)) && !can_go_next(0, None));
    }
}
