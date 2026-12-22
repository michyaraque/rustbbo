use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommunityGoal {
    pub expired: bool,
    pub personal_score: i32,
    pub personal_rank: i32,
    pub total_score: i32,
    pub achieved_level: i32,
    pub score_until_next_level: i32,
    pub percent_towards_next_level: i32,
    pub code: String,
    pub seconds_left: i32,
    pub reward_user_limits: Vec<i32>,
}

impl CommunityGoal {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            expired: r.bool()?,
            personal_score: r.int()?,
            personal_rank: r.int()?,
            total_score: r.int()?,
            achieved_level: r.int()?,
            score_until_next_level: r.int()?,
            percent_towards_next_level: r.int()?,
            code: r.string()?,
            seconds_left: r.int()?,
            reward_user_limits: (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.expired).int(self.personal_score).int(self.personal_rank).int(self.total_score);
        w.int(self.achieved_level).int(self.score_until_next_level).int(self.percent_towards_next_level);
        w.str(&self.code).int(self.seconds_left).int(self.reward_user_limits.len() as i32);
        for limit in &self.reward_user_limits {
            w.int(*limit);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HallOfFameEntry {
    pub user_id: i32,
    pub user_name: String,
    pub figure: String,
    pub rank: i32,
    pub score: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommunityGoalHallOfFame {
    pub goal_code: String,
    pub entries: Vec<HallOfFameEntry>,
}

impl CommunityGoalHallOfFame {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let goal_code = r.string()?;
        let entries = (0..r.int()?.max(0))
            .map(|_| {
                Ok(HallOfFameEntry { user_id: r.int()?, user_name: r.string()?, figure: r.string()?, rank: r.int()?, score: r.int()? })
            })
            .collect::<WireResult<_>>()?;
        Ok(Self { goal_code, entries })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.goal_code).int(self.entries.len() as i32);
        for entry in &self.entries {
            w.int(entry.user_id).str(&entry.user_name).str(&entry.figure).int(entry.rank).int(entry.score);
        }
    }
}

pub fn parse_community_vote_received(r: &mut Reader) -> WireResult<bool> {
    r.bool()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConcurrentUsersState {
    #[default]
    Disabled,
    Active,
    Redeem,
    Rewarded,
}

impl ConcurrentUsersState {
    fn from_wire(state: i32) -> Option<Self> {
        Some(match state {
            0 => Self::Disabled,
            1 => Self::Active,
            2 => Self::Redeem,
            3 => Self::Rewarded,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConcurrentUsersGoal {
    pub state: Option<ConcurrentUsersState>,
    pub user_count: i32,
    pub goal: i32,
}

impl ConcurrentUsersGoal {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { state: ConcurrentUsersState::from_wire(r.int()?), user_count: r.int()?, goal: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetCommunityGoalProgress;

impl Outgoing for GetCommunityGoalProgress {
    const NAME: &'static str = "GetCommunityGoalProgress";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCommunityGoalHallOfFame(pub String);

impl Outgoing for GetCommunityGoalHallOfFame {
    const NAME: &'static str = "GetCommunityGoalHallOfFame";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommunityGoalVote(pub i32);

impl Outgoing for CommunityGoalVote {
    const NAME: &'static str = "CommunityGoalVote";
    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetConcurrentUsersGoalProgress;

impl Outgoing for GetConcurrentUsersGoalProgress {
    const NAME: &'static str = "GetConcurrentUsersGoalProgress";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetConcurrentUsersReward;

impl Outgoing for GetConcurrentUsersReward {
    const NAME: &'static str = "GetConcurrentUsersReward";
    fn write(&self, _: &mut Writer) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn goals_and_their_hall_of_fame_round_trip() {
        let goal = CommunityGoal {
            expired: false,
            personal_score: 12,
            personal_rank: 3,
            total_score: 4_500,
            achieved_level: 1,
            score_until_next_level: 500,
            percent_towards_next_level: 40,
            code: "invented".into(),
            seconds_left: 90,
            reward_user_limits: vec![1, 10, 100],
        };
        assert_eq!(CommunityGoal::parse(&mut Reader::new(&body(|w| goal.write(w)))).unwrap(), goal);
        let entry = HallOfFameEntry { user_id: 7, user_name: "Tester".into(), figure: "hd-180-1".into(), rank: 1, score: 90 };
        let fame = CommunityGoalHallOfFame { goal_code: "invented".into(), entries: vec![entry] };
        assert_eq!(CommunityGoalHallOfFame::parse(&mut Reader::new(&body(|w| fame.write(w)))).unwrap(), fame);
    }

    #[test]
    fn concurrent_users_read_the_state_then_both_counts() {
        let parse = |state: i32| {
            let bytes = body(|w| {
                w.int(state).int(80).int(100);
            });
            ConcurrentUsersGoal::parse(&mut Reader::new(&bytes)).unwrap()
        };
        assert_eq!(parse(2), ConcurrentUsersGoal { state: Some(ConcurrentUsersState::Redeem), user_count: 80, goal: 100 });
        assert_eq!(parse(9).state, None);
    }
}
