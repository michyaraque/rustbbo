use super::events::{parse_timed_events, write_timed_events};
use super::{GameMode, GameObject, TimedEvent, parse_objects, write_objects};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameStatus {
    pub turn: i32,
    pub checksum: i32,
    pub events: Vec<TimedEvent>,
}

impl GameStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { turn: r.int()?, checksum: r.int()?, events: parse_timed_events(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.turn).int(self.checksum);
        write_timed_events(w, &self.events);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FullGameStatus {
    pub remaining_seconds: i32,
    pub duration_seconds: i32,
    pub objects: Vec<GameObject>,
    pub teams: i32,
    pub status: GameStatus,
    pub mode: GameMode,
}

impl FullGameStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        r.int()?;
        let (remaining_seconds, duration_seconds, objects) = (r.int()?, r.int()?, parse_objects(r)?);
        r.int()?;
        let (teams, status) = (r.int()?, GameStatus::parse(r)?);
        let mode = GameMode::parse_or(r, GameMode::from_team_count(teams))?;
        Ok(Self { remaining_seconds, duration_seconds, objects, teams, status, mode })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(0).int(self.remaining_seconds).int(self.duration_seconds);
        write_objects(w, &self.objects);
        w.int(0).int(self.teams);
        self.status.write(w);
        w.int(self.mode.to_wire());
    }
}
