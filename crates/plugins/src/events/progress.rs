use serde::{Deserialize, Serialize};

use crate::progress::{Achievement, DailyTask, PrizeSource, Quest};

/// You have reached a level of an achievement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementUnlocked {
    /// The name of its badge.
    pub name: String,
    /// The code of its badge.
    pub badge: String,
    /// The level you have reached.
    pub level: i32,
    /// The points it gives.
    pub points: i32,
}

/// You have done something of a quest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestAdvanced {
    /// The quest, as it is now.
    pub quest: Quest,
}

/// You have finished a quest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestCompleted {
    /// The quest.
    pub quest: Quest,
}

/// You have done something of a daily task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskAdvanced {
    /// The task, as it is now.
    pub task: DailyTask,
}

/// You have more points in a track of prizes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackAdvanced {
    /// The code of the track.
    pub track: String,
    /// The points you have now.
    pub points: i32,
}

/// You have won something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrizeWon {
    /// Where it comes from.
    pub from: PrizeSource,
    /// The class or the code of what it is, when the hotel says it.
    pub prize: String,
}

/// The achievements you asked for with `Progress.ask_achievements()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievements {
    /// Every one of them.
    pub all: Vec<Achievement>,
}

/// The quests you asked for with `Progress.ask_quests()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quests {
    /// Every one of them.
    pub all: Vec<Quest>,
}

/// The daily tasks you asked for with `Progress.ask_daily_tasks()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTasks {
    /// Every one of them.
    pub all: Vec<DailyTask>,
}
