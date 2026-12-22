use super::GameMode;
use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const DIRECTORY_AVAILABLE: i32 = 0;
const UNLIMITED_GAMES: i32 = -1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameDirectoryStatus {
    pub status: i32,
    pub block_seconds: i32,
    pub games_played: i32,
    pub free_games_left: i32,
    pub death_match_enabled: bool,
    pub cooperative_enabled: bool,
}

impl GameDirectoryStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (status, block_seconds, games_played, free_games_left) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let death_match_enabled = r.remaining() > 0 && r.bool()?;
        let cooperative_enabled = r.remaining() > 0 && r.bool()?;
        Ok(Self { status, block_seconds, games_played, free_games_left, death_match_enabled, cooperative_enabled })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.status).int(self.block_seconds).int(self.games_played).int(self.free_games_left);
        w.bool(self.death_match_enabled).bool(self.cooperative_enabled);
    }

    pub fn is_available(&self) -> bool {
        self.status == DIRECTORY_AVAILABLE
    }

    pub fn has_unlimited_games(&self) -> bool {
        self.free_games_left == UNLIMITED_GAMES
    }
}

int_record!(AccountGameStatus { game_type, free_games_left, games_played });

impl AccountGameStatus {
    pub fn has_unlimited_games(&self) -> bool {
        self.free_games_left == UNLIMITED_GAMES
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinGameError {
    ActiveInstance,
    NoFreeGamesLeft,
    DuplicateMachine,
    Other(i32),
}

impl JoinGameError {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.int()? {
            2 => Self::DuplicateMachine,
            6 | 7 => Self::ActiveInstance,
            8 => Self::NoFreeGamesLeft,
            other => Self::Other(other),
        })
    }
}

int_message!(CheckGameDirectoryStatus() = "Game2CheckGameDirectoryStatus");
int_message!(GetAccountGameStatus(game_type) = "Game2GetAccountGameStatus");
int_message!(StartSnowWar(game) = "Game2StartSnowWar");
int_message!(LeaveGame() = "Game2LeaveGame");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickJoinGame(pub GameMode);

impl Outgoing for QuickJoinGame {
    const NAME: &'static str = "Game2QuickJoinGame";
    fn write(&self, w: &mut Writer) {
        match self.0 {
            GameMode::Teams => {}
            GameMode::DeathMatch => {
                w.int(1);
            }
            GameMode::Cooperative => {
                w.int(2).int(2);
            }
        }
    }
}
