use proto::messages::{RewardTrack, RewardTrackPremium};
use ui::window::Window;

use super::super::locale::Locale;
use super::super::nodes::{caption, show};
use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::windows::panel;
use crate::windows::{WindowPainter, autosize};

const CONFIRM: &str = "confirm_button";
const CANCEL: &str = "cancel_button";
const CLOSE: &str = "header_button_close";
const RETRY_DELAY: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Open,
    Pending,
    Refused { retry_at: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Confirm,
    Cancel,
}

pub struct Confirmation {
    pub track: String,
    pub window: Window,
    phase: Phase,
    opened: bool,
}

fn boost_percent(offer: &RewardTrackPremium) -> i64 {
    ((offer.points_boost - 1.0) * 100.0).round() as i64
}

impl Confirmation {
    pub fn new(track: &RewardTrack, ui: &UiContent, locale: &Locale) -> Self {
        let mut root = ui.reward_track.confirmation.root.clone();
        let offer = track.premium_offer.unwrap_or_default();
        let benefit = |name: &str, param: &str, value: i64| {
            locale.with(&format!("reward_track.premium.confirm.benefit.{name}"), "", &[(param, &value.to_string())])
        };
        caption(&mut root, "benefit_boost_txt", &benefit("boost", "percent", boost_percent(&offer)));
        caption(&mut root, "benefit_instant_points_txt", &benefit("instant_points", "points", offer.instant_points.into()));
        for (row, shown) in [
            ("benefit_boost_row", offer.points_boost > 1.0),
            ("benefit_rewards_row", track.prizes.iter().any(|prize| prize.premium)),
            ("benefit_instant_points_row", offer.instant_points > 0),
            ("benefit_tasks_row", track.tasks.iter().any(|task| task.premium)),
            ("benefit_levels_row", track.tasks.iter().any(|task| task.levels.iter().any(|level| level.premium))),
        ] {
            show(&mut root, row, shown);
        }
        for (text, icon, cost) in
            [("price_credits", "credits_icon", offer.cost_credits), ("price_diamonds", "diamonds_icon", offer.cost_diamonds)]
        {
            caption(&mut root, text, &cost.to_string());
            show(&mut root, text, cost > 0);
            show(&mut root, icon, cost > 0);
        }
        show(&mut root, "plus_txt", offer.cost_credits > 0 && offer.cost_diamonds > 0);
        Self { track: track.id.clone(), window: Window::new(root), phase: Phase::Open, opened: false }
    }

    pub fn answer(&self, path: &[String]) -> Option<Answer> {
        if self.phase != Phase::Open {
            return None;
        }
        if panel::has(path, CONFIRM) {
            Some(Answer::Confirm)
        } else if panel::has(path, CANCEL) || panel::is_close(path) {
            Some(Answer::Cancel)
        } else {
            None
        }
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        for button in [CONFIRM, CANCEL, CLOSE] {
            self.window.enable(button, phase == Phase::Open);
        }
    }

    pub fn wait(&mut self) {
        self.enter(Phase::Pending);
    }

    pub fn refused(&mut self, now: f64) {
        self.enter(Phase::Refused { retry_at: now + RETRY_DELAY });
    }

    pub fn advance(&mut self, now: f64) {
        if matches!(self.phase, Phase::Refused { retry_at } if now >= retry_at) {
            self.enter(Phase::Open);
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        let opening = !std::mem::replace(&mut self.opened, true);
        if opening {
            autosize(&mut self.window, ui, &mut state.text);
            self.window.center(state.screen.size());
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut self.window, &mut state.ui);
        if opening {
            state.ui.activate(self.window.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boosts_read_as_extra_percent() {
        let offer = |points_boost| RewardTrackPremium { points_boost, ..RewardTrackPremium::default() };
        assert_eq!([1.25, 1.0, 2.0].map(|boost| boost_percent(&offer(boost))), [25, 0, 100]);
    }
}
