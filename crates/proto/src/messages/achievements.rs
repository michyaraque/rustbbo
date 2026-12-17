use crate::wire::{Reader, WireResult, Writer};

pub const DISPLAY_NEVER_SHOW_PROGRESS: i32 = 1;
const ACHIEVEMENT_PREFIX: &str = "ACH_";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achievement {
    pub id: i32,
    pub level: i32,
    pub badge_id: String,
    pub score_at_start_of_level: i32,
    pub score_limit_raw: i32,
    pub level_reward_points: i32,
    pub level_reward_point_type: i32,
    pub current_points_raw: i32,
    pub final_level: bool,
    pub category: String,
    pub sub_category: String,
    pub level_count: i32,
    pub display_method: i32,
    pub state: i16,
}

impl Achievement {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.int()?,
            level: r.int()?,
            badge_id: r.string()?,
            score_at_start_of_level: r.int()?,
            score_limit_raw: r.int()?.max(1),
            level_reward_points: r.int()?,
            level_reward_point_type: r.int()?,
            current_points_raw: r.int()?,
            final_level: r.bool()?,
            category: r.string()?,
            sub_category: r.string()?,
            level_count: r.int()?,
            display_method: r.int()?,
            state: r.short()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.level).str(&self.badge_id).int(self.score_at_start_of_level).int(self.score_limit_raw);
        w.int(self.level_reward_points).int(self.level_reward_point_type).int(self.current_points_raw).bool(self.final_level);
        w.str(&self.category).str(&self.sub_category).int(self.level_count).int(self.display_method).short(self.state);
    }

    pub fn code(&self) -> &str {
        let code = self.badge_id.strip_prefix(ACHIEVEMENT_PREFIX).unwrap_or(&self.badge_id);
        code.trim_end_matches(|c: char| c.is_ascii_digit())
    }

    pub fn score_limit(&self) -> i32 {
        self.score_limit_raw - self.score_at_start_of_level
    }

    pub fn current_points(&self) -> i32 {
        self.current_points_raw - self.score_at_start_of_level
    }

    pub fn first_level_achieved(&self) -> bool {
        self.level > 1 || self.final_level
    }

    pub fn achieved_levels(&self) -> i32 {
        if self.final_level { self.level } else { self.level - 1 }
    }

    pub fn set_max_progress(&mut self) {
        self.current_points_raw = self.score_limit_raw;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AchievementList {
    pub achievements: Vec<Achievement>,
    pub default_category: String,
}

pub fn parse_achievements(r: &mut Reader) -> WireResult<AchievementList> {
    let achievements = (0..r.int()?.max(0)).map(|_| Achievement::parse(r)).collect::<WireResult<_>>()?;
    Ok(AchievementList { achievements, default_category: r.string()? })
}

impl AchievementList {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.achievements.len() as i32);
        for a in &self.achievements {
            a.write(w);
        }
        w.str(&self.default_category);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn sample() -> Achievement {
        Achievement {
            id: 12,
            level: 3,
            badge_id: "ACH_RoomEntry3".into(),
            score_at_start_of_level: 20,
            score_limit_raw: 60,
            level_reward_points: 10,
            level_reward_point_type: 0,
            current_points_raw: 35,
            final_level: false,
            category: "explore".into(),
            sub_category: String::new(),
            level_count: 10,
            display_method: 0,
            state: 0,
        }
    }

    #[test]
    fn achievement_list_round_trip() {
        let list = AchievementList { achievements: vec![sample()], default_category: "explore".into() };
        assert_eq!(parse_achievements(&mut Reader::new(&body(|w| list.write(w)))).unwrap(), list);
    }

    #[test]
    fn derived_values_follow_the_level_start() {
        let a = sample();
        assert_eq!((a.code(), a.score_limit(), a.current_points(), a.achieved_levels()), ("RoomEntry", 40, 15, 2));
        assert!(a.first_level_achieved());
        let b = body(|w| {
            let mut zero = sample();
            zero.score_limit_raw = 0;
            zero.write(w);
        });
        assert_eq!(Achievement::parse(&mut Reader::new(&b)).unwrap().score_limit_raw, 1);
    }
}
