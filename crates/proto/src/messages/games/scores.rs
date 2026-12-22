use super::{parse_list, write_list};
use crate::messages::CatalogProduct;
use crate::wire::{Reader, WireResult, Writer};

const GROUP_GENDER: &str = "g";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreEntry {
    pub owner_id: i32,
    pub score: i32,
    pub rank: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
}

impl ScoreEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { owner_id: r.int()?, score: r.int()?, rank: r.int()?, name: r.string()?, figure: r.string()?, gender: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.owner_id).int(self.score).int(self.rank).str(&self.name).str(&self.figure).str(&self.gender);
    }

    pub fn is_group(&self) -> bool {
        self.gender == GROUP_GENDER
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreList {
    pub entries: Vec<ScoreEntry>,
    pub total: i32,
    pub game_type: i32,
}

impl ScoreList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { entries: parse_list(r, ScoreEntry::parse)?, total: r.int()?, game_type: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        write_list(w, &self.entries, ScoreEntry::write);
        w.int(self.total).int(self.game_type);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupScoreList {
    pub scores: ScoreList,
    pub favourite_group: i32,
}

impl GroupScoreList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { scores: ScoreList::parse(r)?, favourite_group: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.scores.write(w);
        w.int(self.favourite_group);
    }
}

int_record!(ScoreWeek { year, week, maximum_offset, current_offset, minutes_until_reset });

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeeklyScoreList {
    pub week: ScoreWeek,
    pub scores: ScoreList,
}

impl WeeklyScoreList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { week: ScoreWeek::parse(r)?, scores: ScoreList::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.week.write(w);
        self.scores.write(w);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeeklyGroupScoreList {
    pub week: ScoreWeek,
    pub groups: GroupScoreList,
}

impl WeeklyGroupScoreList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { week: ScoreWeek::parse(r)?, groups: GroupScoreList::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.week.write(w);
        self.groups.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyGameReward {
    pub game_type: i32,
    pub products: Vec<CatalogProduct>,
    pub minutes_until_next_week: i32,
    pub rewarding: bool,
}

impl WeeklyGameReward {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            game_type: r.int()?,
            products: parse_list(r, CatalogProduct::parse)?,
            minutes_until_next_week: r.int()?,
            rewarding: r.bool()?,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RewardWinner {
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub rank: i32,
    pub score: i32,
}

impl RewardWinner {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { name: r.string()?, figure: r.string()?, gender: r.string()?, rank: r.int()?, score: r.int()? })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeeklyRewardWinners {
    pub game_type: i32,
    pub winners: Vec<RewardWinner>,
}

impl WeeklyRewardWinners {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { game_type: r.int()?, winners: parse_list(r, RewardWinner::parse)? })
    }
}

int_message!(GetFriendsScores(game_type, start_rank, direction, view_size, window_size) = "Game2GetFriendsLeaderboard");
int_message!(GetTotalScores(game_type, start_rank, direction, view_size, window_size) = "Game2GetTotalLeaderboard");
int_message!(GetTotalGroupScores(game_type, start_rank, direction, view_size, window_size) = "Game2GetTotalGroupLeaderboard");
int_message!(
    GetWeeklyFriendsScores(game_type, week_offset, start_rank, direction, view_size, window_size) = "Game2GetWeeklyFriendsLeaderboard"
);
int_message!(GetWeeklyScores(game_type, week_offset, start_rank, direction, view_size, window_size) = "Game2GetWeeklyLeaderboard");
int_message!(
    GetWeeklyGroupScores(game_type, week_offset, start_rank, direction, view_size, window_size) = "Game2GetWeeklyGroupLeaderboard"
);
int_message!(GetWeeklyCompetitiveScores(game_type, week_offset) = "GetWeeklyCompetitiveLeaderboard");
int_message!(GetFriendsWeeklyCompetitiveScores(game_type, week_offset) = "GetFriendsWeeklyCompetitiveLeaderboard");
int_message!(GetWeeklyGameReward(game_type) = "GetWeeklyGameReward");
int_message!(GetWeeklyGameRewardWinners(game_type) = "GetWeeklyGameRewardWinners");
