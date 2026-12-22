use super::{GameLevel, GameMode, GameObject, parse_list, parse_objects, write_list, write_objects};
use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArenaPlayer {
    pub reference_id: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub team: i32,
}

impl ArenaPlayer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { reference_id: r.int()?, name: r.string()?, figure: r.string()?, gender: r.string()?, team: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.reference_id).str(&self.name).str(&self.figure).str(&self.gender).int(self.team);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnterArena {
    pub game_type: i32,
    pub field_type: i32,
    pub teams: i32,
    pub players: Vec<ArenaPlayer>,
    pub level: GameLevel,
    pub mode: GameMode,
}

impl EnterArena {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (game_type, field_type, teams) = (r.int()?, r.int()?, r.int()?);
        let players = parse_list(r, ArenaPlayer::parse)?;
        let level = GameLevel::parse(r)?;
        let mode = GameMode::parse_or(r, GameMode::from_team_count(teams))?;
        Ok(Self { game_type, field_type, teams, players, level, mode })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterArenaError {
    AlreadyStarted,
    Other(i32),
}

impl EnterArenaError {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.int()? {
            1 => Self::AlreadyStarted,
            other => Self::Other(other),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageStillLoading {
    pub percentage: i32,
    pub finished_players: Vec<i32>,
}

impl StageStillLoading {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { percentage: r.int()?, finished_players: parse_list(r, |r| r.int())? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.percentage);
        write_list(w, &self.finished_players, |id, w| {
            w.int(*id);
        });
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageStarting {
    pub game_type: i32,
    pub room_type: String,
    pub countdown: i32,
    pub objects: Vec<GameObject>,
}

impl StageStarting {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { game_type: r.int()?, room_type: r.string()?, countdown: r.int()?, objects: parse_objects(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.game_type).str(&self.room_type).int(self.countdown);
        write_objects(w, &self.objects);
    }
}

int_record!(PlayerExitedArena { user_id, object_id });

int_message!(LoadStageReady(percentage) = "Game2LoadStageReady");
int_message!(PlayAgain() = "Game2PlayAgain");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitGame {
    pub return_to_room: bool,
}

impl Outgoing for ExitGame {
    const NAME: &'static str = "Game2ExitGame";
    fn write(&self, w: &mut Writer) {
        w.bool(self.return_to_room);
    }
}
