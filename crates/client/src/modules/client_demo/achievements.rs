use proto::messages::{Achievement, AchievementList};

use super::room::Sink;

struct Entry {
    id: i32,
    badge: &'static str,
    category: &'static str,
    level: i32,
    levels: i32,
    points: (i32, i32, i32),
}

const fn entry(id: i32, badge: &'static str, category: &'static str, level: i32, levels: i32, points: (i32, i32, i32)) -> Entry {
    Entry { id, badge, category, level, levels, points }
}

const ENTRIES: [Entry; 15] = [
    entry(1, "Login", "identity", 5, 10, (30, 41, 50)),
    entry(2, "Motto", "identity", 2, 1, (1, 1, 1)),
    entry(3, "AvatarLooks", "identity", 2, 1, (1, 1, 1)),
    entry(4, "EmailVerification", "identity", 1, 1, (0, 0, 1)),
    entry(5, "RoomEntry", "explore", 3, 10, (20, 26, 40)),
    entry(6, "GuideEnrollmentLifetime", "explore", 1, 5, (0, 0, 1)),
    entry(15, "CameraPhotoCount", "explore", 5, 10, (50, 60, 100)),
    entry(7, "RespectGiven", "social", 2, 10, (2, 4, 10)),
    entry(8, "RespectEarned", "social", 1, 10, (0, 0, 1)),
    entry(9, "Friendlistsize", "social", 4, 10, (10, 14, 20)),
    entry(10, "RoomDecoFurniCount", "room_builder", 3, 10, (25, 31, 50)),
    entry(11, "RoomDecoHosting", "room_builder", 1, 10, (0, 0, 60)),
    entry(12, "PetLover", "pets", 1, 10, (0, 0, 5)),
    entry(13, "BattleBallPlayer", "games", 1, 10, (0, 3, 10)),
    entry(14, "FreezePlayer", "games", 2, 10, (10, 12, 30)),
];
const DEFAULT_CATEGORY: &str = "";
const SCORE: i32 = 1240;
const REWARD_POINTS: i32 = 10;
const REWARD_DUCKETS: i32 = 0;

fn achievement(e: &Entry) -> Achievement {
    let final_level = e.level > e.levels;
    let level = e.level.min(e.levels);
    let (start, current, limit) = e.points;
    Achievement {
        id: e.id,
        level,
        badge_id: format!("ACH_{}{level}", e.badge),
        score_at_start_of_level: start,
        score_limit_raw: limit,
        level_reward_points: REWARD_POINTS,
        level_reward_point_type: REWARD_DUCKETS,
        current_points_raw: current,
        final_level,
        category: e.category.into(),
        sub_category: String::new(),
        level_count: e.levels,
        display_method: 0,
        state: 0,
    }
}

pub fn send_all(out: &mut impl Sink) -> Result<(), String> {
    let list = AchievementList { achievements: ENTRIES.iter().map(achievement).collect(), default_category: DEFAULT_CATEGORY.into() };
    out.send("Achievements", |w| list.write(w))
}

pub fn send_score(out: &mut impl Sink) -> Result<(), String> {
    out.send("AchievementsScore", |w| {
        w.int(SCORE);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_single_level_achievements_are_final() {
        let motto = achievement(&ENTRIES[1]);
        assert!(motto.final_level);
        assert_eq!((motto.level, motto.badge_id.as_str()), (1, "ACH_Motto1"));
        let login = achievement(&ENTRIES[0]);
        assert_eq!((login.badge_id.as_str(), login.final_level, login.score_limit()), ("ACH_Login5", false, 20));
    }
}
