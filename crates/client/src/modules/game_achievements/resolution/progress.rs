use proto::messages::AchievementResolutionProgress;

use super::sheet::{Sheet, Tone};
use crate::content::localization::Params;
use crate::host::State;
use crate::session::badges::{badge_description, badge_name};

const VIEW: &str = "achievement_resolution_progress";
const BAR_LEFT: &str = "achieved_left";
const BAR_MIDDLE: &str = "achieved_mid";
const BAR_RIGHT: &str = "achieved_right";
const PROGRESS_TEXT: &str = "progress_text";
const PROGRESS_KEY: &str = "resolution.progress.progress";
const COUNTDOWN: &str = "time_left_widget";
pub const RESET: &str = "reset_button";

pub struct ProgressSheet {
    pub sheet: Sheet,
    pub furni_id: i32,
    pub achievement_id: i32,
    full_width: i32,
}

fn share(progress: i32, total: i32) -> f64 {
    if total > 0 { (f64::from(progress) / f64::from(total)).min(1.0) } else { 0.0 }
}

impl ProgressSheet {
    pub fn open(state: &mut State) -> Option<Self> {
        let sheet = Sheet::open(state, VIEW)?;
        let full_width = sheet.window.root.find(BAR_MIDDLE).map_or(0, |bar| bar.rect.w);
        Some(Self { sheet, furni_id: 0, achievement_id: 0, full_width })
    }

    pub fn is_about(&self, achievement_id: i32) -> bool {
        self.sheet.window.visible && self.achievement_id == achievement_id
    }

    pub fn show(&mut self, state: &State, message: &AchievementResolutionProgress, now: f64) {
        let Some(boot) = state.boot.as_ref() else { return };
        let texts = &boot.gamedata.texts;
        if self.achievement_id != message.achievement_id {
            self.sheet.centre();
            for part in [BAR_LEFT, BAR_MIDDLE, BAR_RIGHT] {
                self.sheet.show_part(part, false);
            }
        }
        (self.furni_id, self.achievement_id) = (message.furni_id, message.achievement_id);
        self.fill_bar(share(message.progress, message.total));
        let text = texts.get(PROGRESS_KEY).unwrap_or_default();
        let text = text.fill_param("progress", &message.progress.to_string()).fill_param("total", &message.total.to_string());
        self.sheet.caption(PROGRESS_TEXT, text);
        self.sheet.badge(&message.badge_code, Tone::Color);
        self.sheet.caption("achievement.name", badge_name(|key| texts.get(key), &message.badge_code));
        self.sheet.caption("achievement.desc", badge_description(|key| texts.get(key), &state.badge_limits, &message.badge_code));
        self.sheet.count_down(COUNTDOWN, message.seconds_left, now);
        self.sheet.window.visible = true;
    }

    fn fill_bar(&mut self, share: f64) {
        if share > 0.0 {
            self.sheet.show_part(BAR_LEFT, true);
            self.sheet.show_part(BAR_MIDDLE, true);
            self.sheet.show_part(BAR_RIGHT, share >= 1.0);
        }
        if let Some(bar) = self.sheet.window.node_mut(BAR_MIDDLE) {
            bar.rect.w = (f64::from(self.full_width) * share) as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_never_overflows() {
        assert_eq!([(0, 4), (1, 4), (9, 4), (3, 0)].map(|(progress, total)| share(progress, total)), [0.0, 0.25, 1.0, 0.0]);
    }
}
