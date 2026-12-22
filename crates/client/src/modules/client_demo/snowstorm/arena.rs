use platform::clock::Duration;
use proto::messages::games::*;
use snowwar::{Arena, SUBTURNS_PER_TURN, Stage};

use super::super::room::Sink;
use super::field::{objects, parsed_level, write_level};
use super::lobby::{GUESTS, lobby, player, teams};
use super::{DemoSnowstorm, FIELD, FIRST_SNOWBALL, STAGE_SECONDS, Sent, Step, TURN};

const COUNTDOWN_SECONDS: i32 = 5;
const RESULT_SECONDS: i32 = 15;
const TURNS_PER_SECOND: f32 = 1000.0 / 150.0;

impl DemoSnowstorm {
    pub(super) fn enter_arena(&mut self, out: &mut impl Sink) -> Sent {
        self.step = Step::Loading { finished: 0 };
        let mode = self.mode;
        let lobby = lobby(mode, GUESTS.len() + 1);
        out.send("Game2GameStarted", |w| lobby.write(w))?;
        out.send("Game2EnterArena", |w| {
            w.int(SNOW_WAR_GAME_TYPE).int(FIELD).int(teams(mode)).int(lobby.players.len() as i32);
            for player in &lobby.players {
                w.int(player.user_id).str(&player.name).str(&player.figure).str(&player.gender).int(player.team);
            }
            write_level(w, mode);
            w.int(mode.to_wire());
        })?;
        out.send("Game2StageLoad", |w| {
            w.int(SNOW_WAR_GAME_TYPE);
        })
    }

    pub(super) fn send_finished(&self, out: &mut impl Sink, players: usize) -> Sent {
        let finished_players = (0..players).map(|index| player(index, self.mode).user_id).collect();
        let percentage = (100 * players / (GUESTS.len() + 1)) as i32;
        let loading = StageStillLoading { percentage, finished_players };
        out.send("Game2StageStillLoading", |w| loading.write(w))
    }

    pub(super) fn start_stage(&mut self, out: &mut impl Sink) -> Sent {
        let mut arena = Arena::new(Stage::new(&parsed_level(self.mode)?, self.mode, teams(self.mode)));
        arena.load(objects(self.mode));
        log::info!("demo snowstorm: {:?} match with {} players", self.mode, GUESTS.len() + 1);
        self.arena = Some(Box::new(arena));
        self.pending.clear();
        self.next_id = FIRST_SNOWBALL;
        self.games_played += 1;
        self.free_games = (self.free_games - 1).max(0);
        self.step = Step::Countdown;
        self.wait(Duration::from_secs(COUNTDOWN_SECONDS as u64));
        let starting = StageStarting {
            game_type: SNOW_WAR_GAME_TYPE,
            room_type: String::new(),
            countdown: COUNTDOWN_SECONDS,
            objects: objects(self.mode),
        };
        out.send("Game2StageStarting", |w| starting.write(w))
    }

    pub(super) fn play_turn(&mut self, out: &mut impl Sink) -> Sent {
        self.due += TURN;
        let Some(mut arena) = self.arena.take() else { return Ok(()) };
        let turn = arena.turn();
        for _ in 0..SUBTURNS_PER_TURN {
            arena.pulse();
        }
        arena.drain_effects().for_each(drop);
        self.turns += 1;
        let outcome = arena.stage().snowman().map_or(SnowmanOutcome::Pending, |snowman| snowman.outcome);
        if self.turns as f32 >= STAGE_SECONDS as f32 * TURNS_PER_SECOND || outcome != SnowmanOutcome::Pending {
            return self.end_stage(out, arena.stage(), outcome);
        }
        let events = self.decide(arena.stage());
        let status = status(&arena, turn, events);
        for event in &status.events {
            arena.schedule(turn + 1, event.clone());
        }
        self.arena = Some(arena);
        out.send("Game2GameStatus", |w| status.write(w))
    }

    pub(super) fn send_full_status(&self, out: &mut impl Sink) -> Sent {
        let Some(arena) = &self.arena else { return Ok(()) };
        let elapsed = (self.turns as f32 / TURNS_PER_SECOND) as i32;
        let full = FullGameStatus {
            remaining_seconds: STAGE_SECONDS - elapsed,
            duration_seconds: STAGE_SECONDS,
            objects: arena.stage().snapshot(),
            teams: teams(self.mode),
            status: status(arena, arena.turn() - 1, Vec::new()),
            mode: self.mode,
        };
        out.send("Game2FullGameStatus", |w| full.write(w))
    }

    fn end_stage(&mut self, out: &mut impl Sink, stage: &Stage, snowman: SnowmanOutcome) -> Sent {
        self.step = Step::Results { rematch: false };
        self.wait(Duration::from_secs(RESULT_SECONDS as u64));
        for name in ["Game2StageRunning", "Game2StageEnding"] {
            out.send(name, |w| {
                w.int(0);
            })?;
        }
        let ending = ending(stage, self.mode, snowman);
        out.send("Game2GameEnding", |w| ending.write(w))
    }
}

pub(super) fn status(arena: &Arena, turn: i32, events: Vec<GameEvent>) -> GameStatus {
    let checksum = arena.checksum(turn).unwrap_or_default() as i32;
    GameStatus { turn, checksum, events: events.into_iter().map(|event| TimedEvent { subturn: 0, event }).collect() }
}

fn ending(stage: &Stage, mode: GameMode, snowman: SnowmanOutcome) -> GameEnding {
    let players: Vec<(i32, TeamPlayer)> = stage
        .humans()
        .filter(|human| !human.is_bot())
        .map(|human| {
            let kills = human.score / 10;
            let stats = PlayerStats { score: human.score, kills, snowball_hits: human.score - kills * 5, ..Default::default() };
            let player = TeamPlayer {
                name: human.name.clone(),
                user_id: human.user_id,
                figure: human.figure.clone(),
                gender: human.gender.clone(),
                score: human.score,
                stats,
            };
            (human.team, player)
        })
        .collect();
    let best = players.iter().max_by_key(|(_, player)| player.score).map_or(0, |(_, player)| player.user_id);
    let scores = stage.team_scores();
    let teams: Vec<TeamScore> = scores
        .iter()
        .zip(1..)
        .map(|(score, team)| {
            let members = players.iter().filter(|(of, _)| *of == team).map(|(_, player)| player.clone());
            TeamScore { team, score: *score, players: members.collect() }
        })
        .collect();
    let is_tie = mode == GameMode::Teams && scores.first() == scores.last();
    let winning_team = if scores.first() > scores.last() { 1 } else { 2 };
    GameEnding {
        seconds_to_next_state: RESULT_SECONDS,
        result: GameResult {
            death_match: mode == GameMode::DeathMatch,
            result: if is_tie { 2 } else { 0 },
            winner_id: if mode == GameMode::DeathMatch { best } else { winning_team },
        },
        teams,
        highlights: GameHighlights { most_kills_player: best, most_hits_player: best },
        mode,
        snowman,
    }
}
