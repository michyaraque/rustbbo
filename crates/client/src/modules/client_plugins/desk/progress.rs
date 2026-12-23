use plugins::api::ProgressHost;
use plugins::events::EventKind;
use plugins::progress::RewardTrack;
use proto::messages::{CancelQuest, GetDailyTasks};

use super::Desk;
use crate::modules::client_plugins::translate::answers::MINE;

impl ProgressHost for Desk<'_, '_> {
    fn ask_achievements(&mut self) {
        self.await_answer(EventKind::Achievements, MINE);
        self.ctx.send("GetAchievements", |_| {});
    }

    fn ask_quests(&mut self) {
        self.await_answer(EventKind::Quests, MINE);
        self.ctx.send("GetQuests", |_| {});
    }

    fn ask_daily_tasks(&mut self) {
        self.await_answer(EventKind::DailyTasks, MINE);
        self.ctx.post(&GetDailyTasks);
    }

    fn reward_tracks(&mut self) -> Vec<RewardTrack> {
        self.kept.records.borrow().progress.as_ref().map(|progress| progress.tracks.clone()).unwrap_or_default()
    }

    fn accept_quest(&mut self, quest: i32) {
        self.send_number("AcceptQuest", quest);
    }

    fn cancel_quest(&mut self) {
        self.ctx.post(&CancelQuest);
    }
}
