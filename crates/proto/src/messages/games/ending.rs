use super::{GameMode, SnowmanOutcome, parse_list, write_list};
use crate::wire::{Reader, WireResult, Writer};

const TIE: i32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameResult {
    pub death_match: bool,
    pub result: i32,
    pub winner_id: i32,
}

impl GameResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { death_match: r.bool()?, result: r.int()?, winner_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.death_match).int(self.result).int(self.winner_id);
    }

    pub fn is_tie(&self) -> bool {
        self.result == TIE
    }
}

int_record!(PlayerStats {
    score,
    kills,
    deaths,
    snowball_hits,
    snowball_hits_taken,
    snowballs_thrown,
    snowballs_created,
    snowballs_from_machine,
    friendly_hits,
    friendly_kills,
});

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamPlayer {
    pub name: String,
    pub user_id: i32,
    pub figure: String,
    pub gender: String,
    pub score: i32,
    pub stats: PlayerStats,
}

impl TeamPlayer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            name: r.string()?,
            user_id: r.int()?,
            figure: r.string()?,
            gender: r.string()?,
            score: r.int()?,
            stats: PlayerStats::parse(r)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.name).int(self.user_id).str(&self.figure).str(&self.gender).int(self.score);
        self.stats.write(w);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamScore {
    pub team: i32,
    pub score: i32,
    pub players: Vec<TeamPlayer>,
}

impl TeamScore {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { team: r.int()?, score: r.int()?, players: parse_list(r, TeamPlayer::parse)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.team).int(self.score);
        write_list(w, &self.players, TeamPlayer::write);
    }
}

int_record!(GameHighlights { most_kills_player, most_hits_player });

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameEnding {
    pub seconds_to_next_state: i32,
    pub result: GameResult,
    pub teams: Vec<TeamScore>,
    pub highlights: GameHighlights,
    pub mode: GameMode,
    pub snowman: SnowmanOutcome,
}

impl GameEnding {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (seconds_to_next_state, result) = (r.int()?, GameResult::parse(r)?);
        let teams = parse_list(r, TeamScore::parse)?;
        let highlights = GameHighlights::parse(r)?;
        let mode = GameMode::parse_or(r, if result.death_match { GameMode::DeathMatch } else { GameMode::Teams })?;
        let snowman = if r.remaining() > 0 { SnowmanOutcome::from_wire(r.int()?)? } else { SnowmanOutcome::Pending };
        Ok(Self { seconds_to_next_state, result, teams, highlights, mode, snowman })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.seconds_to_next_state);
        self.result.write(w);
        write_list(w, &self.teams, TeamScore::write);
        self.highlights.write(w);
        w.int(self.mode.to_wire()).int(self.snowman.to_wire());
    }
}
