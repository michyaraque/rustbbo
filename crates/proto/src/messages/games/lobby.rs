use super::{GameMode, parse_list, write_list};
use crate::messages::{AchievementList, parse_achievements};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LobbyPlayer {
    pub user_id: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub team: i32,
    pub skill_level: i32,
    pub total_score: i32,
    pub score_to_next_level: i32,
}

impl LobbyPlayer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            user_id: r.int()?,
            name: r.string()?,
            figure: r.string()?,
            gender: r.string()?,
            team: r.int()?,
            skill_level: r.int()?,
            total_score: r.int()?,
            score_to_next_level: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.name).str(&self.figure).str(&self.gender);
        w.int(self.team).int(self.skill_level).int(self.total_score).int(self.score_to_next_level);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameLobby {
    pub game_id: i32,
    pub level_name: String,
    pub game_type: i32,
    pub field_type: i32,
    pub teams: i32,
    pub maximum_players: i32,
    pub owner: String,
    pub level_entry_id: i32,
    pub players: Vec<LobbyPlayer>,
    pub mode: GameMode,
}

impl GameLobby {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (game_id, level_name, game_type, field_type) = (r.int()?, r.string()?, r.int()?, r.int()?);
        let (teams, maximum_players, owner, level_entry_id) = (r.int()?, r.int()?, r.string()?, r.int()?);
        let players = parse_list(r, LobbyPlayer::parse)?;
        if r.remaining() > 0 {
            for _ in 0..r.int()?.max(0) {
                r.int()?;
                r.int()?;
            }
            r.int()?;
        }
        let mode = GameMode::parse_or(r, GameMode::from_team_count(teams))?;
        Ok(Self { game_id, level_name, game_type, field_type, teams, maximum_players, owner, level_entry_id, players, mode })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.game_id).str(&self.level_name).int(self.game_type).int(self.field_type);
        w.int(self.teams).int(self.maximum_players).str(&self.owner).int(self.level_entry_id);
        write_list(w, &self.players, LobbyPlayer::write);
        w.int(0).int(0).int(self.mode.to_wire());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserJoinedGame {
    pub player: LobbyPlayer,
    pub switched_team: bool,
}

impl UserJoinedGame {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { player: LobbyPlayer::parse(r)?, switched_team: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.player.write(w);
        w.bool(self.switched_team);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserGameAchievements {
    pub game_type: i32,
    pub achievements: AchievementList,
}

impl UserGameAchievements {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { game_type: r.int()?, achievements: parse_achievements(r)? })
    }
}

int_message!(GetUserGameAchievements(game_type) = "GetUserGameAchievements");
