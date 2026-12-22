const LEADERBOARD_LINK: &str = "badge_leaderboard";

pub(super) fn badge_leaderboard_link(kind: i32, rarity: i32, page: i32) -> String {
    format!("{LEADERBOARD_LINK}/{kind}/{rarity}/{page}")
}
