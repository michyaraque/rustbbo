use assets::gamedata::Variables;
use proto::messages::{AchievementResolutions, ResolutionAchievement};
use ui::layout::Node;

use super::sheet::{Sheet, Tone};
use crate::host::State;
use crate::modules::game_achievements::view::badge_image;
use crate::session::badges::{PointLimits, badge_description, badge_name};
use crate::windows::panel::{has, is_close};

const VIEW: &str = "achievements_resolutions";
const ITEM_VIEW: &str = "achievement_simple";
const GRID: &str = "achievements";
const ITEM_PREFIX: &str = "resolution:";
const ITEM_REGION: &str = "bg_region";
const SELECTED: &str = "bg_selected_bitmap";
const ITEM_BADGE: &str = "achievement_pic_bitmap";
const SAVE: &str = "save_button";
const DISABLED_REASON: &str = "disabled.reason";
const COUNTDOWN: &str = "countdown_widget";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Save,
    Achievement(usize),
}

pub fn classify(path: &[String]) -> Option<Click> {
    if is_close(path) {
        Some(Click::Close)
    } else if has(path, SAVE) {
        Some(Click::Save)
    } else if has(path, ITEM_REGION) {
        path.iter().find_map(|name| name.strip_prefix(ITEM_PREFIX)?.parse().ok()).map(Click::Achievement)
    } else {
        None
    }
}

fn item_name(index: usize) -> String {
    format!("{ITEM_PREFIX}{index}")
}

fn tone(achievement: &ResolutionAchievement) -> Tone {
    if achievement.is_selectable() { Tone::Color } else { Tone::Grey }
}

fn item(template: &Node, index: usize, achievement: &ResolutionAchievement) -> Node {
    let mut item = template.clone();
    item.name = item_name(index).into();
    if let Some(badge) = item.find_mut(ITEM_BADGE) {
        badge_image(badge, &achievement.badge_id, tone(achievement) == Tone::Grey);
    }
    item
}

pub struct Choice {
    pub sheet: Sheet,
    template: Node,
    offer: AchievementResolutions,
    selected: usize,
}

impl Choice {
    pub fn open(state: &mut State, offer: AchievementResolutions, now: f64) -> Option<Self> {
        let sheet = Sheet::open(state, VIEW)?;
        let template = state.instantiate(ITEM_VIEW)?;
        let mut choice = Self { sheet, template, offer, selected: 0 };
        choice.fill(state, now);
        Some(choice)
    }

    pub fn update(&mut self, state: &State, offer: AchievementResolutions, now: f64) {
        self.offer = offer;
        self.fill(state, now);
    }

    fn fill(&mut self, state: &State, now: f64) {
        self.sheet.window.visible = true;
        self.sheet.count_down(COUNTDOWN, self.offer.seconds_left, now);
        if let Some(grid) = self.sheet.window.node_mut(GRID) {
            grid.children = self.offer.achievements.iter().enumerate().map(|(i, a)| item(&self.template, i, a)).collect();
        }
        if let Some(boot) = state.boot.as_ref() {
            self.select(&boot.gamedata.texts, &state.badge_limits, 0);
        }
    }

    pub fn furni_id(&self) -> i32 {
        self.offer.furni_id
    }

    pub fn selected_id(&self) -> Option<i32> {
        self.offer.achievements.get(self.selected).map(|achievement| achievement.id)
    }

    fn mark(&mut self, index: usize, selected: bool) {
        if let Some(mark) = self.sheet.window.node_at_mut(&[&item_name(index), SELECTED]) {
            mark.visible = selected;
        }
    }

    pub fn select(&mut self, texts: &Variables, limits: &PointLimits, index: usize) {
        let Some(achievement) = self.offer.achievements.get(index).cloned() else { return };
        self.mark(self.selected, false);
        self.selected = index;
        self.mark(index, true);
        let sheet = &mut self.sheet;
        sheet.caption("achievement.name", badge_name(|key| texts.get(key), &achievement.badge_id));
        sheet.caption("achievement.description", badge_description(|key| texts.get(key), limits, &achievement.badge_id));
        sheet.caption("achievement.level", achievement.level.to_string());
        sheet.badge(&achievement.badge_id, tone(&achievement));
        let selectable = achievement.is_selectable();
        sheet.show_part(SAVE, selectable);
        sheet.show_part(DISABLED_REASON, !selectable);
        if !selectable {
            sheet.caption(DISABLED_REASON, texts.get(&format!("resolution.disabled.{}", achievement.state)).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn clicks_find_the_achievement_or_the_button() {
        assert_eq!(classify(&path(&["", "achievements", "resolution:3", "bg_region"])), Some(Click::Achievement(3)));
        assert_eq!(classify(&path(&["", "save_button"])), Some(Click::Save));
        assert_eq!(classify(&path(&["", "header_button_close"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", "resolution:3"])), None);
    }

    #[test]
    fn items_of_unavailable_achievements_are_grey() {
        let badge = Node { name: ITEM_BADGE.into(), ..Node::default() };
        let template = Node { children: vec![badge], ..Node::default() };
        let achievement = |state| ResolutionAchievement { id: 1, level: 1, badge_id: "ACH_Test1".into(), required_level: 2, state };
        let grey = |state| item(&template, 0, &achievement(state)).children[0].var("greyscale").map(str::to_owned);
        assert_eq!((grey(0).as_deref(), grey(2).as_deref()), (Some("false"), Some("true")));
    }
}
