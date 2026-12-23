use std::time::Duration;

use plugins::belongings::Price;
use plugins::events::{
    AchievementUnlocked, Achievements, DailyTasks, Event, PrizeWon, QuestAdvanced, QuestCompleted, Quests, TaskAdvanced, TrackAdvanced,
};
use plugins::progress::{Achievement, DailyTask, PrizeSource, Quest, RewardTrack, TaskState};
use proto::messages::{
    CalendarDoorOpened, CraftingResult, DailyTaskStatus, DailyTaskUpdate, QuestData, RecyclerFinished, RecyclerOutcome,
    RewardTrackProgress, RewardTracks, parse_achievement_level_up, parse_achievements, parse_daily_tasks, parse_quest_completed,
    parse_quests,
};
use proto::wire::{Reader, WireResult};

use super::purse::currency;
use crate::host::State;
use crate::modules::client_plugins::people::text;
use crate::modules::client_plugins::translate::answers::MINE;
use crate::session::badges::badge_name;

/// The daily tasks and the tracks of prizes, as the hotel says them.
#[derive(Default)]
pub struct Progress {
    tasks: Vec<DailyTask>,
    pub tracks: Vec<RewardTrack>,
}

fn seconds(count: i32) -> Duration {
    Duration::from_secs(count.max(0).unsigned_abs().into())
}

fn quest(state: &State, quest: &QuestData) -> Quest {
    let reward = currency(quest.activity_point_type).filter(|_| quest.reward_currency_amount > 0);
    Quest {
        id: quest.id,
        name: text(state, &format!("{}.name", quest.quest_key())).unwrap_or_else(|| quest.localization_code.clone()),
        campaign: quest.campaign_code.clone(),
        done: quest.completed_steps,
        needed: quest.total_steps,
        is_accepted: quest.accepted,
        reward: reward.map(|currency| Price { amount: quest.reward_currency_amount, currency }),
        time_left: Some(quest.seconds_left).filter(|left| *left > 0).map(seconds),
    }
}

fn task_state(status: DailyTaskStatus) -> TaskState {
    match status {
        DailyTaskStatus::Active => TaskState::Active,
        DailyTaskStatus::Completed => TaskState::Completed,
        DailyTaskStatus::Claimed => TaskState::Claimed,
    }
}

fn tasks(r: &mut Reader) -> WireResult<Vec<DailyTask>> {
    let tasks = parse_daily_tasks(r)?.into_iter();
    let described = tasks.map(|task| DailyTask {
        id: task.id,
        code: task.code,
        done: task.repeats,
        needed: task.required,
        state: task_state(task.status),
        time_left: seconds(task.seconds_left),
    });
    Ok(described.collect())
}

fn track(track: &proto::messages::RewardTrack) -> RewardTrack {
    let is_ready = |prize: &&proto::messages::RewardTrackPrize| {
        prize.available && !prize.claimed && prize.required_points <= track.points && (track.premium || !prize.premium)
    };
    RewardTrack {
        code: track.id.clone(),
        points: track.points,
        needed: track.prizes.iter().map(|prize| prize.required_points).max().unwrap_or_default(),
        is_premium: track.premium,
        prizes_ready: track.prizes.iter().filter(is_ready).count() as u32,
    }
}

pub fn answer(state: &State, name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
    let event = match name {
        "Achievements" => {
            let all = parse_achievements(r)?.achievements;
            let described = all.iter().map(|one| Achievement {
                id: one.id,
                name: badge_name(|key| text(state, key), &one.badge_id),
                badge: one.badge_id.clone(),
                category: one.category.clone(),
                level: one.level,
                levels: one.level_count,
                done: one.current_points(),
                needed: one.score_limit(),
                is_finished: one.final_level && one.current_points() >= one.score_limit(),
            });
            Achievements { all: described.collect() }.into()
        }
        "Quests" => Quests { all: parse_quests(r)?.quests.iter().map(|one| quest(state, one)).collect() }.into(),
        "DailyTasksActiveList" => DailyTasks { all: tasks(r)? }.into(),
        _ => return Ok(None),
    };
    Ok(Some((MINE, event)))
}

impl Progress {
    pub fn hear(&mut self, state: &State, name: &str, r: &mut Reader, happened: &mut Vec<Event>) -> WireResult<()> {
        match name {
            "Quest" => happened.push(QuestAdvanced { quest: quest(state, &QuestData::parse(r)?) }.into()),
            "QuestCompleted" => happened.push(QuestCompleted { quest: quest(state, &parse_quest_completed(r)?.quest) }.into()),
            "AchievementNotification" => {
                let up = parse_achievement_level_up(r)?;
                let name = badge_name(|key| text(state, key), &up.badge.code);
                happened.push(AchievementUnlocked { name, badge: up.badge.code, level: up.level, points: up.points }.into());
            }
            "DailyTasksActiveList" => self.tasks = tasks(r)?,
            "DailyTasksTasksAdded" => self.tasks.extend(tasks(r)?),
            "DailyTasksTaskUpdate" => {
                let update = DailyTaskUpdate::parse(r)?;
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == update.id) {
                    (task.done, task.state, task.time_left) = (update.repeats, task_state(update.status), seconds(update.seconds_left));
                    happened.push(TaskAdvanced { task: task.clone() }.into());
                }
            }
            "RewardTracks" => self.tracks = RewardTracks::parse(r)?.tracks.iter().map(track).collect(),
            "RewardTrackProgress" => {
                let progress = RewardTrackProgress::parse(r)?;
                if let Some(track) = self.tracks.iter_mut().find(|track| track.code == progress.track) {
                    track.points = progress.points;
                }
                happened.push(TrackAdvanced { track: progress.track, points: progress.points }.into());
            }
            "CampaignCalendarDoorOpened" => {
                let door = CalendarDoorOpened::parse(r)?;
                if door.opened {
                    let prize = if door.furni_class.is_empty() { door.product } else { door.furni_class };
                    happened.push(PrizeWon { from: PrizeSource::Calendar, prize }.into());
                }
            }
            "RecyclerFinished" => {
                if RecyclerFinished::parse(r)?.outcome == RecyclerOutcome::Done {
                    happened.push(PrizeWon { from: PrizeSource::Recycler, prize: String::new() }.into());
                }
            }
            "CraftingResult" => {
                let crafted = CraftingResult::parse(r)?.product;
                happened.extend(crafted.map(|product| PrizeWon { from: PrizeSource::Crafting, prize: product.class }.into()));
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::client_plugins::translate::body_of;

    #[test]
    fn a_task_is_told_when_it_advances() {
        let state = Engine::new(Settings::default(), |_| {}).state;
        let mut progress = Progress::default();
        let mut happened = Vec::new();
        let task = proto::messages::DailyTask { id: 4, code: "walk".into(), required: 5, ..Default::default() };
        let list = body_of(|w| proto::messages::write_daily_tasks(w, &[task]));
        let heard = progress.hear(&state, "DailyTasksActiveList", &mut Reader::new(&list), &mut happened);
        assert_eq!((heard, happened.len()), (Ok(()), 0));
        let update = DailyTaskUpdate { id: 4, repeats: 5, status: DailyTaskStatus::Completed, seconds_left: 60 };
        progress.hear(&state, "DailyTasksTaskUpdate", &mut Reader::new(&body_of(|w| update.write(w))), &mut happened).expect("a message");
        let Some(Event::TaskAdvanced(TaskAdvanced { task })) = happened.first() else { panic!("{happened:?}") };
        assert_eq!((task.done, task.needed, task.state), (5, 5, TaskState::Completed));
    }
}
