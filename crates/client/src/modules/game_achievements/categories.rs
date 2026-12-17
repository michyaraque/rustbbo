use proto::messages::Achievement;

pub const ARCHIVE: &str = "archive";
pub const NEW: &str = "new";
pub const WIRED_GAMES: &str = "wired_games";
const MISC: &str = "misc";
const ARCHIVED_STATE: i16 = 2;
const CONTROL_BY_WIRED_STATE: i16 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub code: String,
    pub achievements: Vec<Achievement>,
}

impl Category {
    fn new(code: &str) -> Self {
        Self { code: code.to_string(), achievements: Vec::new() }
    }

    fn update(&mut self, achievement: &Achievement) {
        for slot in self.achievements.iter_mut().filter(|a| a.id == achievement.id) {
            *slot = achievement.clone();
        }
    }

    pub fn progress(&self) -> i32 {
        self.achievements.iter().map(Achievement::achieved_levels).sum()
    }

    pub fn max_progress(&self) -> i32 {
        self.achievements.iter().map(|a| a.level_count).sum()
    }

    pub fn visible_in_list(&self) -> bool {
        self.code != NEW && self.code != WIRED_GAMES
    }
}

#[derive(Debug, Clone, Default)]
pub struct Categories {
    list: Vec<Category>,
}

impl Categories {
    pub fn new(achievements: Vec<Achievement>, new_codes: &[&str]) -> Self {
        let mut archive = Category::new(ARCHIVE);
        let mut wired = Category::new(WIRED_GAMES);
        let mut list: Vec<Category> = Vec::new();
        let mut misc: Option<Category> = None;
        let mut fresh = Vec::new();
        for a in achievements {
            if a.category.is_empty() || (a.state == CONTROL_BY_WIRED_STATE && a.category != WIRED_GAMES) {
                continue;
            }
            if new_codes.contains(&a.code()) {
                fresh.push(a.clone());
            }
            let target = if a.state == ARCHIVED_STATE || a.category == ARCHIVE {
                &mut archive
            } else if a.category == WIRED_GAMES {
                &mut wired
            } else if a.category == MISC {
                misc.get_or_insert_with(|| Category::new(MISC))
            } else {
                match list.iter().position(|c| c.code == a.category) {
                    Some(i) => &mut list[i],
                    None => {
                        list.push(Category::new(&a.category));
                        list.last_mut().expect("just pushed")
                    }
                }
            };
            target.achievements.push(a);
        }
        list.extend(misc);
        list.push(archive);
        list.push(wired);
        if !fresh.is_empty() {
            list.push(Category { code: NEW.to_string(), achievements: fresh });
        }
        Self { list }
    }

    #[cfg(test)]
    pub fn list(&self) -> &[Category] {
        &self.list
    }

    pub fn visible(&self) -> impl Iterator<Item = &Category> {
        self.list.iter().filter(|c| c.visible_in_list())
    }

    pub fn get(&self, code: &str) -> Option<&Category> {
        self.list.iter().find(|c| c.code == code)
    }

    pub fn update(&mut self, achievement: &Achievement) {
        if achievement.category.is_empty() {
            return;
        }
        for category in self.list.iter_mut().filter(|c| c.code == achievement.category || c.code == NEW) {
            category.update(achievement);
        }
    }

    pub fn set_max_progress(&mut self, id: i32) {
        for a in self.list.iter_mut().flat_map(|c| c.achievements.iter_mut()).filter(|a| a.id == id) {
            a.set_max_progress();
        }
    }

    pub fn progress(&self) -> i32 {
        self.list.iter().map(Category::progress).sum()
    }

    pub fn max_progress(&self) -> i32 {
        self.list.iter().map(Category::max_progress).sum()
    }
}

#[cfg(test)]
pub(crate) fn achievement(id: i32, badge: &str, category: &str, level: i32, levels: i32) -> Achievement {
    Achievement {
        id,
        level,
        badge_id: badge.into(),
        score_at_start_of_level: 0,
        score_limit_raw: 10,
        level_reward_points: 5,
        level_reward_point_type: 0,
        current_points_raw: 4,
        final_level: false,
        category: category.into(),
        sub_category: String::new(),
        level_count: levels,
        display_method: 0,
        state: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_keep_first_seen_order_with_misc_archive_wired_and_new_last() {
        let mut archived = achievement(4, "ACH_Old1", "social", 1, 1);
        archived.state = ARCHIVED_STATE;
        let mut wired_only = achievement(5, "ACH_Trick1", "social", 1, 1);
        wired_only.state = CONTROL_BY_WIRED_STATE;
        let all = vec![
            achievement(1, "ACH_Misc2", MISC, 2, 5),
            achievement(2, "ACH_Login3", "identity", 3, 10),
            achievement(3, "ACH_Friend1", "social", 1, 4),
            archived,
            wired_only,
            achievement(6, "ACH_Nameless1", "", 1, 1),
            achievement(7, "ACH_Login8", "identity", 8, 10),
        ];
        let c = Categories::new(all, &["Friend"]);
        let codes: Vec<&str> = c.list().iter().map(|c| c.code.as_str()).collect();
        assert_eq!(codes, vec!["identity", "social", MISC, ARCHIVE, WIRED_GAMES, NEW]);
        let visible: Vec<&str> = c.visible().map(|c| c.code.as_str()).collect();
        assert_eq!(visible, vec!["identity", "social", MISC, ARCHIVE]);
        assert_eq!(c.get(ARCHIVE).unwrap().achievements[0].id, 4);
        assert_eq!(c.get(NEW).unwrap().achievements[0].id, 3);
        let identity = c.get("identity").unwrap();
        assert_eq!((identity.progress(), identity.max_progress()), (2 + 7, 20));
    }

    #[test]
    fn updates_replace_the_achievement_in_its_category_and_new() {
        let mut c = Categories::new(vec![achievement(3, "ACH_Friend1", "social", 1, 4)], &["Friend"]);
        let mut next = achievement(3, "ACH_Friend2", "social", 2, 4);
        next.final_level = false;
        c.update(&next);
        assert_eq!(c.get("social").unwrap().achievements[0].level, 2);
        assert_eq!(c.get(NEW).unwrap().achievements[0].level, 2);
        c.set_max_progress(3);
        assert_eq!(c.get("social").unwrap().achievements[0].current_points(), 10);
        assert_eq!((c.progress(), c.max_progress()), (2, 8));
    }
}
