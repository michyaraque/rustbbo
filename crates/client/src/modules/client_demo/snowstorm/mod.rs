mod arena;
mod bots;
mod field;
mod lobby;
mod scores;

use platform::clock::{Duration, Instant};
use proto::messages::games::*;
use proto::wire::Reader;
use snowwar::Arena;

use self::lobby::{GUESTS, player};
use self::scores::{send_scores, write_offers};
use super::room::Sink;

pub const HANDLED: &[&str] = &[
    "Game2CheckGameDirectoryStatus",
    "GetSnowWarGameTokensOffer",
    "PurchaseSnowWarGameTokensOffer",
    "Game2GetAccountGameStatus",
    "Game2QuickJoinGame",
    "Game2LeaveGame",
    "Game2ExitGame",
    "Game2LoadStageReady",
    "Game2SetUserMoveTarget",
    "Game2MakeSnowball",
    "Game2ThrowSnowballAtHuman",
    "Game2ThrowSnowballAtPosition",
    "Game2RequestFullStatusUpdate",
    "Game2GameChat",
    "Game2PlayAgain",
    "Game2GetFriendsLeaderboard",
    "Game2GetTotalLeaderboard",
    "Game2GetTotalGroupLeaderboard",
    "Game2GetWeeklyFriendsLeaderboard",
    "Game2GetWeeklyLeaderboard",
    "Game2GetWeeklyGroupLeaderboard",
];

type Sent = Result<(), String>;

const OWN_USER: i32 = 1;
const FREE_GAMES: i32 = 5;
const FIELD: i32 = 10;
const SIDE: i32 = 24;
const JOIN_EVERY: Duration = Duration::from_millis(900);
const LOAD_EVERY: Duration = Duration::from_millis(700);
const LOBBY_SECONDS: i32 = 4;
const STAGE_SECONDS: i32 = 60;
const TURN: Duration = Duration::from_millis(150);
const MACHINE: i32 = 51;
const PILE: i32 = 52;
const SNOWMAN: i32 = 70;
const FIRST_SNOWBALL: i32 = 1000;
const WAVES: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Closed,
    Joining(usize),
    Counting,
    Loading { finished: usize },
    Countdown,
    Playing,
    Results { rematch: bool },
}

pub struct DemoSnowstorm {
    step: Step,
    now: Instant,
    due: Instant,
    mode: GameMode,
    games_played: i32,
    free_games: i32,
    arena: Option<Box<Arena>>,
    turns: i32,
    next_id: i32,
    random: u32,
    pending: Vec<GameEvent>,
}

impl Default for DemoSnowstorm {
    fn default() -> Self {
        Self {
            step: Step::Closed,
            now: Instant::now(),
            due: Instant::now(),
            mode: GameMode::Teams,
            games_played: 3,
            free_games: FREE_GAMES,
            arena: None,
            turns: 0,
            next_id: FIRST_SNOWBALL,
            random: 7,
            pending: Vec::new(),
        }
    }
}

pub fn linked(link: &str) -> Option<QuickJoinGame> {
    match link.strip_prefix("demo/snowstorm/")? {
        "teams" => Some(QuickJoinGame(GameMode::Teams)),
        "free" => Some(QuickJoinGame(GameMode::DeathMatch)),
        "snowman" => Some(QuickJoinGame(GameMode::Cooperative)),
        _ => None,
    }
}

impl DemoSnowstorm {
    fn wait(&mut self, time: Duration) {
        self.due = self.now + time;
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
        match name {
            "Game2CheckGameDirectoryStatus" => {
                let status = GameDirectoryStatus {
                    games_played: self.games_played,
                    free_games_left: self.free_games,
                    death_match_enabled: true,
                    cooperative_enabled: true,
                    ..Default::default()
                };
                out.send("Game2GameDirectoryStatus", |w| status.write(w))
            }
            "GetSnowWarGameTokensOffer" => out.send("SnowWarGameTokens", write_offers),
            "PurchaseSnowWarGameTokensOffer" => {
                self.free_games += 10;
                self.send_account(out)
            }
            "Game2GetAccountGameStatus" => self.send_account(out),
            "Game2QuickJoinGame" => {
                self.mode = match r.int() {
                    Ok(1) => GameMode::DeathMatch,
                    Ok(_) => GameMode::Cooperative,
                    Err(_) => GameMode::Teams,
                };
                self.open_lobby(out)
            }
            "Game2LeaveGame" | "Game2ExitGame" => {
                self.step = Step::Closed;
                self.arena = None;
                Ok(())
            }
            "Game2LoadStageReady" if self.step == Step::Closed => Ok(()),
            "Game2LoadStageReady" => {
                self.step = Step::Loading { finished: 1 };
                self.wait(LOAD_EVERY);
                self.send_finished(out, 1)
            }
            "Game2RequestFullStatusUpdate" => self.send_full_status(out),
            "Game2GameChat" => {
                let message = r.string().unwrap_or_default();
                out.send("Game2GameChatFromPlayer", |w| {
                    w.int(OWN_USER).str(&message);
                })
            }
            "Game2PlayAgain" => {
                if matches!(self.step, Step::Results { .. }) {
                    self.step = Step::Results { rematch: true };
                }
                out.send("Game2PlayerRematches", |w| {
                    w.int(OWN_USER);
                })
            }
            _ if name.ends_with("Leaderboard") => send_scores(out, name, r),
            _ => {
                self.play(name, r);
                Ok(())
            }
        }
    }

    fn send_account(&self, out: &mut impl Sink) -> Sent {
        let status = AccountGameStatus { game_type: SNOW_WAR_GAME_TYPE, free_games_left: self.free_games, games_played: self.games_played };
        out.send("Game2AccountGameStatus", |w| status.write(w))
    }

    fn play(&mut self, name: &str, r: &mut Reader) {
        if self.step != Step::Playing {
            return;
        }
        let mut next = || r.int().unwrap_or(0);
        let event = match name {
            "Game2SetUserMoveTarget" => GameEvent::MoveTarget { human: OWN_USER, x: next(), y: next() },
            "Game2MakeSnowball" => GameEvent::MakeSnowball { human: OWN_USER },
            "Game2ThrowSnowballAtHuman" => GameEvent::ThrowAtHuman { human: OWN_USER, target: next(), trajectory: Trajectory(next()) },
            "Game2ThrowSnowballAtPosition" => {
                GameEvent::ThrowAtPosition { human: OWN_USER, x: next(), y: next(), trajectory: Trajectory(next()) }
            }
            _ => return,
        };
        self.pending.push(event);
    }

    pub fn tick(&mut self, out: &mut impl Sink, now: Instant) -> Sent {
        self.now = now;
        if self.step == Step::Closed || now < self.due {
            return Ok(());
        }
        match self.step {
            Step::Joining(joined) if joined <= GUESTS.len() => {
                self.step = Step::Joining(joined + 1);
                self.wait(JOIN_EVERY);
                let joined = UserJoinedGame { player: player(joined, self.mode), switched_team: false };
                out.send("Game2UserJoinedGame", |w| joined.write(w))
            }
            Step::Joining(_) => {
                self.step = Step::Counting;
                self.wait(Duration::from_secs(LOBBY_SECONDS as u64));
                out.send("Game2StartCounter", |w| {
                    w.int(LOBBY_SECONDS);
                })
            }
            Step::Counting => self.enter_arena(out),
            Step::Countdown => {
                self.step = Step::Playing;
                self.turns = 0;
                self.wait(TURN);
                out.send("Game2StageRunning", |w| {
                    w.int(STAGE_SECONDS);
                })
            }
            Step::Playing => self.play_turn(out),
            Step::Results { rematch } => {
                out.send("Game2GameRejoin", |w| {
                    w.int(-1);
                })?;
                self.step = Step::Closed;
                if rematch { self.open_lobby(out) } else { Ok(()) }
            }
            Step::Loading { finished: 0 } | Step::Closed => Ok(()),
            Step::Loading { finished } if finished <= GUESTS.len() => {
                self.step = Step::Loading { finished: finished + 1 };
                self.wait(LOAD_EVERY);
                self.send_finished(out, finished + 1)
            }
            Step::Loading { .. } => self.start_stage(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::arena::status;
    use super::field::{objects, parsed_level};
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::game_snowwar::{Phase, SnowWarGame};
    use proto::wire::Writer;
    use snowwar::{SUBTURNS_PER_TURN, Stage};

    #[derive(Default)]
    struct Mailbox(Vec<(String, Vec<u8>)>);

    impl Sink for Mailbox {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut bytes = Vec::new();
            let mut w = Writer::begin(&mut bytes, 0);
            body(&mut w);
            w.finish();
            self.0.push((name.to_owned(), bytes.split_off(6)));
            Ok(())
        }
    }

    fn play_whole_match(mode: GameMode) {
        const FRAME: Duration = Duration::from_millis(16);
        let mut engine = Engine::new(Settings::default(), |modules| {
            modules.register::<SnowWarGame>();
        });
        engine.modules.load(&mut engine.state, "game_snowwar").unwrap();
        let (mut demo, mut mailbox) = (DemoSnowstorm::default(), Mailbox::default());
        let mut now = demo.now;
        engine.modules.bus.outbox.send("Game2QuickJoinGame", |w| match mode {
            GameMode::Teams => {}
            GameMode::DeathMatch => {
                w.int(1);
            }
            GameMode::Cooperative => {
                w.int(2).int(2);
            }
        });
        let mut requests = Vec::new();
        for _ in 0..8000 {
            engine.modules.bus.outbox.drain(|name, frame| requests.push((name, frame[6..].to_vec())));
            for (name, body) in requests.drain(..) {
                assert_ne!(name, "Game2RequestFullStatusUpdate", "{mode:?} lost its synchronization");
                demo.handle(&mut mailbox, name, &mut Reader::new(&body)).unwrap();
            }
            demo.tick(&mut mailbox, now).unwrap();
            for (name, body) in mailbox.0.drain(..) {
                engine.modules.packet(&mut engine.state, &name, &body);
                if name == "Game2StageLoad" {
                    engine.state.snow_war.stage_is_ready(&mut engine.modules.bus);
                }
            }
            engine.modules.update(&mut engine.state, FRAME.as_secs_f32());
            now += FRAME;
            if engine.state.snow_war.phase == Phase::GameOver {
                break;
            }
        }
        let results = engine.state.snow_war.results.as_ref().expect("the match ends");
        assert_eq!(results.players.len(), GUESTS.len() + 1);
        assert!(results.players.iter().any(|entry| entry.player.score > 0), "{mode:?} without points");
    }

    #[test]
    fn every_mode_plays_a_whole_match_in_sync() {
        [GameMode::Teams, GameMode::DeathMatch, GameMode::Cooperative].into_iter().for_each(play_whole_match);
    }

    #[test]
    fn a_full_status_restores_the_match() {
        let mut arena = Arena::new(Stage::new(&parsed_level(GameMode::Teams).unwrap(), GameMode::Teams, 2));
        arena.load(objects(GameMode::Teams));
        let mut demo = DemoSnowstorm::default();
        for _ in 0..80 {
            (0..SUBTURNS_PER_TURN).for_each(|_| arena.pulse());
            let turn = arena.turn() - 1;
            let status = status(&arena, turn, demo.decide(arena.stage()));
            status.events.into_iter().for_each(|event| arena.schedule(turn + 1, event));
        }
        let mut copy = Arena::new(Stage::new(&parsed_level(GameMode::Teams).unwrap(), GameMode::Teams, 2));
        copy.load(arena.stage().snapshot());
        assert_eq!(copy.stage().snapshot(), arena.stage().snapshot());
    }
}
