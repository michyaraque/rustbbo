use proto::messages::{Achievement, AchievementList};

use super::categories::{Categories, Category, WIRED_GAMES};

const WIRED_PREFIX: &str = "WF_";
const ACHIEVEMENTS_IN_ROOM: [&str; 0] = [];
pub const PENDING_LEVEL_DELAY: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Request,
    Log { kind: String, action: &'static str },
}

#[derive(Default)]
pub struct Controller {
    pub categories: Option<Categories>,
    pub category: Option<String>,
    pub selected: Option<Achievement>,
    pub visible: bool,
    unseen: Vec<Achievement>,
    pending_level: Option<(Achievement, f64)>,
    pending_category: Option<String>,
    show_on_received: bool,
}

impl Controller {
    pub fn show(&mut self) -> Option<Outcome> {
        if self.categories.is_none() {
            self.show_on_received = true;
            return Some(Outcome::Request);
        }
        self.visible = true;
        None
    }

    pub fn close(&mut self) {
        self.unseen.clear();
        self.visible = false;
    }

    pub fn on_achievements(&mut self, list: AchievementList, new_codes: &[&str]) -> Option<Outcome> {
        if self.categories.is_none() {
            self.categories = Some(Categories::new(list.achievements, new_codes));
        }
        if !self.show_on_received {
            return None;
        }
        self.show_on_received = false;
        self.visible = true;
        let code = self.pending_category.clone().unwrap_or(list.default_category);
        if self.category_exists(&code) {
            self.pending_category = None;
            return self.pick_category(&code);
        }
        None
    }

    pub fn on_achievement(&mut self, achievement: Achievement, now: f64) {
        let Some(categories) = self.categories.as_mut() else { return };
        let current = self.selected.as_ref().is_some_and(|s| s.id == achievement.id);
        if !current && !self.unseen.iter().any(|u| u.id == achievement.id) {
            self.unseen.push(achievement.clone());
        }
        let selected_level = self.selected.as_ref().map_or(0, |s| s.level);
        if current && achievement.level > selected_level {
            if let Some(selected) = self.selected.as_mut() {
                selected.set_max_progress();
                categories.set_max_progress(selected.id);
            }
            self.pending_level = Some((achievement, now + PENDING_LEVEL_DELAY));
        } else {
            categories.update(&achievement);
            if current {
                self.selected = Some(achievement);
            }
        }
    }

    pub fn tick(&mut self, now: f64) -> bool {
        if !self.pending_level.as_ref().is_some_and(|(_, at)| now >= *at) {
            return false;
        }
        let (Some((pending, _)), Some(categories)) = (self.pending_level.take(), self.categories.as_mut()) else { return false };
        categories.update(&pending);
        self.selected = Some(pending);
        true
    }

    fn category_exists(&self, code: &str) -> bool {
        self.categories.as_ref().is_some_and(|c| c.get(code).is_some())
    }

    pub fn select_category_link(&mut self, code: &str) -> Option<Outcome> {
        if self.category_exists(code) {
            self.pick_category(code)
        } else {
            self.pending_category = Some(code.to_string());
            None
        }
    }

    pub fn pick_category(&mut self, code: &str) -> Option<Outcome> {
        let category = self.categories.as_ref()?.get(code)?;
        self.selected = category.achievements.first().cloned();
        self.category = Some(code.to_string());
        Some(Outcome::Log { kind: code.to_string(), action: "Category selected" })
    }

    pub fn pick_visible_category(&mut self, index: usize) -> Option<Outcome> {
        let code = self.categories.as_ref()?.visible().nth(index)?.code.clone();
        self.pick_category(&code)
    }

    pub fn current_category(&self) -> Option<&Category> {
        self.categories.as_ref()?.get(self.category.as_deref()?)
    }

    fn visible_achievement(&self, achievement: &Achievement) -> bool {
        if self.category.as_deref() != Some(WIRED_GAMES) {
            return true;
        }
        let Some(code) = achievement.code().strip_prefix(WIRED_PREFIX) else { return false };
        ACHIEVEMENTS_IN_ROOM.contains(&code)
    }

    pub fn shown_achievements(&self) -> Vec<&Achievement> {
        self.current_category().map(|c| c.achievements.iter().filter(|a| self.visible_achievement(a)).collect()).unwrap_or_default()
    }

    pub fn select_achievement(&mut self, index: usize) -> Option<Outcome> {
        self.selected = self.shown_achievements().get(index).map(|a| (*a).clone());
        self.selected.as_ref().map(|a| Outcome::Log { kind: a.id.to_string(), action: "Achievement selected" })
    }

    pub fn back(&mut self) {
        if let Some(code) = self.category.take() {
            self.unseen.retain(|a| a.category != code);
        }
        self.selected = None;
    }

    pub fn is_unseen(&self, id: i32) -> bool {
        self.unseen.iter().any(|a| a.id == id)
    }

    pub fn unseen_in(&self, code: &str) -> usize {
        self.unseen.iter().filter(|a| a.category == code).count()
    }

    pub fn needs_scrolling(&self, columns: usize, max_rows: usize) -> bool {
        self.current_category().map_or(0, |c| c.achievements.len()) > max_rows * columns
    }
}

#[cfg(test)]
mod tests {
    use super::super::categories::achievement;
    use super::*;

    fn loaded() -> Controller {
        let mut c = Controller::default();
        assert_eq!(c.show(), Some(Outcome::Request));
        let list = AchievementList {
            achievements: vec![achievement(1, "ACH_Login3", "identity", 3, 10), achievement(2, "ACH_Friend1", "social", 1, 4)],
            default_category: String::new(),
        };
        assert_eq!(c.on_achievements(list, &[]), None);
        c
    }

    #[test]
    fn showing_requests_once_and_opens_on_the_reply() {
        let c = loaded();
        assert!(c.visible);
        assert_eq!(c.category, None);
    }

    #[test]
    fn a_pending_category_link_is_picked_when_the_list_arrives() {
        let mut c = Controller::default();
        c.show();
        assert_eq!(c.select_category_link("social"), None);
        let list = AchievementList { achievements: vec![achievement(2, "ACH_Friend1", "social", 1, 4)], default_category: String::new() };
        assert!(matches!(c.on_achievements(list, &[]), Some(Outcome::Log { .. })));
        assert_eq!((c.category.as_deref(), c.selected.as_ref().map(|a| a.id)), (Some("social"), Some(2)));
    }

    #[test]
    fn a_level_up_of_the_selected_achievement_waits_before_switching() {
        let mut c = loaded();
        c.pick_category("identity");
        c.on_achievement(achievement(1, "ACH_Login4", "identity", 4, 10), 10.0);
        assert_eq!(c.selected.as_ref().map(|a| (a.level, a.current_points())), Some((3, 10)));
        assert!(!c.tick(11.0));
        assert!(c.tick(12.0));
        assert_eq!(c.selected.as_ref().map(|a| a.level), Some(4));
        assert_eq!(c.current_category().unwrap().achievements[0].level, 4);
    }

    #[test]
    fn other_updates_become_unseen_until_leaving_their_category() {
        let mut c = loaded();
        c.on_achievement(achievement(2, "ACH_Friend2", "social", 2, 4), 0.0);
        assert_eq!(c.unseen_in("social"), 1);
        assert!(c.is_unseen(2));
        c.pick_category("social");
        c.back();
        assert_eq!(c.unseen_in("social"), 0);
        c.on_achievement(achievement(2, "ACH_Friend3", "social", 3, 4), 0.0);
        c.close();
        assert!(!c.is_unseen(2));
    }
}
