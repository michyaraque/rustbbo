use crate::progress::RewardTrack;

/// Your achievements, quests, daily tasks and tracks of prizes.
#[plugin_macros::calls(Progress)]
pub trait ProgressHost {
    /// Asks for your achievements. They arrive in the event `achievements`.
    #[needs(Progress)]
    #[while_drawing]
    fn ask_achievements(&mut self);

    /// Asks for the quests there are now. They arrive in the event `quests`.
    #[needs(Progress)]
    #[while_drawing]
    fn ask_quests(&mut self);

    /// Asks for the tasks of today. They arrive in the event `daily_tasks`.
    #[needs(Progress)]
    #[while_drawing]
    fn ask_daily_tasks(&mut self);

    /// The tracks of prizes, once the hotel has said them.
    #[needs(Progress)]
    fn reward_tracks(&mut self) -> Vec<RewardTrack>;

    /// Begins a quest, by its number.
    #[needs(Quests)]
    fn accept_quest(&mut self, quest: i32);

    /// Leaves the quest you are doing.
    #[needs(Quests)]
    fn cancel_quest(&mut self);
}
