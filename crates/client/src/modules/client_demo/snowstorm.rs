use platform::clock::{Duration, Instant};
use proto::messages::games::*;
use proto::wire::{Reader, Writer};
use snowwar::{Arena, Human, SUBTURNS_PER_TURN, Stage, TILE_WIDTH, TilePosition};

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
const OWN_FIGURE: &str = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
const GUESTS: [(i32, &str, &str); 3] = [
    (901, "Frostina", "hr-515-33.hd-600-3.ch-630-92.lg-700-82.sh-725-62"),
    (902, "Icicle", "hr-100-61.hd-180-7.ch-215-92.lg-280-64.sh-300-91"),
    (903, "Flurry", "hr-890-35.hd-600-8.ch-822-73.lg-720-82.sh-740-62"),
];
const FREE_GAMES: i32 = 5;
const FIELD: i32 = 10;
const SIDE: i32 = 24;
const JOIN_EVERY: Duration = Duration::from_millis(900);
const LOAD_EVERY: Duration = Duration::from_millis(700);
const LOBBY_SECONDS: i32 = 4;
const COUNTDOWN_SECONDS: i32 = 5;
const STAGE_SECONDS: i32 = 60;
const RESULT_SECONDS: i32 = 15;
const TURN: Duration = Duration::from_millis(150);
const TURNS_PER_SECOND: f32 = 1000.0 / 150.0;
const MACHINE: i32 = 51;
const PILE: i32 = 52;
const SNOWMAN: i32 = 70;
const FIRST_SNOWBALL: i32 = 1000;
const FIRST_BOT: i32 = 500;
const WAVE_ENEMIES: i32 = 2;
const WAVES: i32 = 2;
const SNOWMAN_HIT_POINTS: i32 = 20;
const TREE_HEIGHT: i32 = 6000;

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

fn player(index: usize, mode: GameMode) -> LobbyPlayer {
    let (user_id, name, figure) = if index == 0 { (OWN_USER, "Demo", OWN_FIGURE) } else { GUESTS[index - 1] };
    LobbyPlayer {
        user_id,
        name: name.into(),
        figure: figure.into(),
        gender: if index.is_multiple_of(2) { "M" } else { "F" }.into(),
        team: if mode == GameMode::Teams { index as i32 % 2 + 1 } else { 1 },
        skill_level: 4 + index as i32 * 7,
        total_score: 120 + index as i32 * 40,
        score_to_next_level: 300,
    }
}

fn teams(mode: GameMode) -> i32 {
    if mode == GameMode::DeathMatch { 1 } else { 2 }
}

fn lobby(mode: GameMode, players: usize) -> GameLobby {
    GameLobby {
        game_id: 77,
        level_name: "demo".into(),
        game_type: SNOW_WAR_GAME_TYPE,
        field_type: FIELD,
        teams: teams(mode),
        maximum_players: GUESTS.len() as i32 + 1,
        owner: "Demo".into(),
        level_entry_id: 1,
        players: (0..players).map(|index| player(index, mode)).collect(),
        mode,
    }
}

struct Furniture {
    name: &'static str,
    id: i32,
    x: i32,
    y: i32,
    height: i32,
}

const FURNITURE: [Furniture; 9] = [
    Furniture { name: "snst_tree1", id: 101, x: 6, y: 7, height: TREE_HEIGHT },
    Furniture { name: "snst_tree1_d", id: 102, x: 17, y: 8, height: TREE_HEIGHT },
    Furniture { name: "snst_tree1", id: 103, x: 9, y: 18, height: TREE_HEIGHT },
    Furniture { name: "snst_block1", id: 104, x: 11, y: 9, height: 3000 },
    Furniture { name: "snst_block1", id: 105, x: 12, y: 14, height: 3000 },
    Furniture { name: "snst_iceblock", id: 106, x: 4, y: 13, height: 4000 },
    Furniture { name: "snst_fence", id: 107, x: 19, y: 15, height: 2000 },
    Furniture { name: "snst_ballpile", id: 100 + MACHINE, x: 8, y: 11, height: 0 },
    Furniture { name: "snst_ballpile", id: 100 + PILE, x: 15, y: 11, height: 0 },
];
const TREES: std::ops::Range<usize> = 0..3;

fn furniture(mode: GameMode) -> impl Iterator<Item = &'static Furniture> + Clone {
    FURNITURE.iter().chain((mode == GameMode::Cooperative).then_some(&SNOWMAN_FURNITURE))
}

const SNOWMAN_FURNITURE: Furniture = Furniture { name: "xmas_c18_snowman", id: 170, x: 12, y: 11, height: 0 };

fn height_map() -> String {
    let row = |y: i32| -> String {
        let is_corner = |x: i32| x.min(SIDE - 1 - x) + y.min(SIDE - 1 - y) < 4;
        (0..SIDE).map(|x| if is_corner(x) { 'x' } else { '0' }).collect()
    };
    (0..SIDE).map(row).collect::<Vec<_>>().join("\r")
}

fn write_level(w: &mut Writer, mode: GameMode) {
    let pieces = furniture(mode);
    w.int(SIDE).int(SIDE).str(&height_map()).int(pieces.clone().count() as i32);
    for piece in pieces {
        w.str(piece.name).int(piece.id).int(piece.x).int(piece.y).int(1).int(1).int(piece.height).int(0).int(0);
        w.bool(piece.height == 0).int(0).str("0");
    }
}

fn parsed_level(mode: GameMode) -> Result<GameLevel, String> {
    let mut bytes = Vec::new();
    let mut w = Writer::begin(&mut bytes, 0);
    write_level(&mut w, mode);
    w.finish();
    GameLevel::parse(&mut Reader::new(&bytes[6..])).map_err(|error| error.to_string())
}

fn human(id: i32, source: &LobbyPlayer, tile: TilePosition, bot: i32) -> HumanData {
    let location = (tile.x * TILE_WIDTH as i32, tile.y * TILE_WIDTH as i32);
    HumanData {
        variables: HumanVariables {
            id,
            x: location.0,
            y: location.1,
            tile_x: tile.x,
            tile_y: tile.y,
            body_direction: if source.team == 1 { 2 } else { 6 },
            hit_points: if bot == 0 { 5 } else { 2 },
            snowballs: 5,
            bot,
            next_tile_x: tile.x,
            next_tile_y: tile.y,
            move_target_x: location.0,
            move_target_y: location.1,
            team: source.team,
            user_id: source.user_id,
            ..Default::default()
        },
        name: source.name.clone(),
        mission: String::new(),
        figure: source.figure.clone(),
        gender: source.gender.clone(),
    }
}

fn objects(mode: GameMode) -> Vec<GameObject> {
    let players = lobby(mode, GUESTS.len() + 1).players;
    let humans = players.iter().enumerate().map(|(index, player)| {
        let column = if index.is_multiple_of(2) { 4 } else { SIDE - 5 };
        GameObject::Human(human(index as i32 + 1, player, TilePosition { x: column, y: 9 + index as i32 }, 0))
    });
    let at = |piece: &Furniture| (piece.x * TILE_WIDTH as i32, piece.y * TILE_WIDTH as i32);
    let trees = FURNITURE[TREES].iter().zip(60..).map(|(piece, id)| {
        let (x, y) = at(piece);
        GameObject::Tree(TreeData { id, x, y, height: TREE_HEIGHT, fuse_object_id: piece.id, maximum_hits: 4, ..Default::default() })
    });
    let (machine, pile) = (&FURNITURE[7], &FURNITURE[8]);
    let supplies = [
        GameObject::Machine(MachineData {
            id: MACHINE,
            x: at(machine).0,
            y: at(machine).1,
            maximum_snowballs: 5,
            snowballs: 2,
            fuse_object_id: machine.id,
            ..Default::default()
        }),
        GameObject::Pile(PileData {
            id: PILE,
            x: at(pile).0,
            y: at(pile).1,
            maximum_snowballs: 12,
            snowballs: 12,
            fuse_object_id: pile.id,
        }),
    ];
    let snowman = (mode == GameMode::Cooperative).then(|| {
        let (x, y) = at(&SNOWMAN_FURNITURE);
        let variables = SnowmanVariables {
            id: SNOWMAN,
            x,
            y,
            direction: 4,
            collision_height: 5000,
            maximum_hit_points: SNOWMAN_HIT_POINTS,
            hit_points: SNOWMAN_HIT_POINTS,
            total_waves: WAVES,
            ..Default::default()
        };
        GameObject::Snowman(SnowmanData { variables, outcome: SnowmanOutcome::Pending })
    });
    humans.chain(trees).chain(supplies).chain(snowman).collect()
}

fn is_beside(human: &Human, piece: &Furniture) -> bool {
    let tile = TilePosition::containing(human.location);
    (tile.x - piece.x).abs() <= 1 && (tile.y - piece.y).abs() <= 1
}

impl DemoSnowstorm {
    fn roll(&mut self, sides: u32) -> u32 {
        self.random = self.random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.random >> 16) % sides
    }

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

    fn open_lobby(&mut self, out: &mut impl Sink) -> Sent {
        self.step = Step::Joining(1);
        self.arena = None;
        self.wait(JOIN_EVERY);
        let lobby = lobby(self.mode, 1);
        out.send("Game2GameCreated", |w| lobby.write(w))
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

    fn enter_arena(&mut self, out: &mut impl Sink) -> Sent {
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

    fn send_finished(&self, out: &mut impl Sink, players: usize) -> Sent {
        let finished_players = (0..players).map(|index| player(index, self.mode).user_id).collect();
        let percentage = (100 * players / (GUESTS.len() + 1)) as i32;
        let loading = StageStillLoading { percentage, finished_players };
        out.send("Game2StageStillLoading", |w| loading.write(w))
    }

    fn start_stage(&mut self, out: &mut impl Sink) -> Sent {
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

    fn play_turn(&mut self, out: &mut impl Sink) -> Sent {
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

    fn send_full_status(&self, out: &mut impl Sink) -> Sent {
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

    fn decide(&mut self, stage: &Stage) -> Vec<GameEvent> {
        let mut events = Vec::new();
        for event in std::mem::take(&mut self.pending) {
            self.accept(stage, event, &mut events);
        }
        for human in stage.humans().filter(|human| human.id != OWN_USER && human.can_move() && !human.is_defeated_bot()) {
            if let Some(event) = self.guest_event(stage, human) {
                self.accept(stage, event, &mut events);
            }
        }
        let supplies = [(MACHINE, &FURNITURE[7]), (PILE, &FURNITURE[8])];
        for human in stage.humans().filter(|human| !human.is_moving && human.can_move() && human.can_make_snowballs()) {
            if let Some((machine, _)) = supplies.iter().find(|(_, piece)| is_beside(human, piece))
                && self.turns % 4 == 0
            {
                events.push(GameEvent::TakeFromMachine { human: human.id, machine: *machine });
            }
        }
        if self.turns % 20 == 0 {
            events.push(GameEvent::MachineCreatesSnowball { machine: MACHINE });
        }
        self.send_wave(stage, &mut events);
        events
    }

    fn accept(&mut self, stage: &Stage, event: GameEvent, events: &mut Vec<GameEvent>) {
        let throw = match event {
            GameEvent::ThrowAtHuman { human, target, trajectory } => {
                let Some(target) = stage.human(target) else { return };
                Some((human, target.location.x as i32, target.location.y as i32, trajectory))
            }
            GameEvent::ThrowAtPosition { human, x, y, trajectory } => Some((human, x, y, trajectory)),
            _ => None,
        };
        if let Some((human, x, y, trajectory)) = throw {
            if !stage.human(human).is_some_and(Human::can_throw_snowballs) {
                return;
            }
            events.extend([event, GameEvent::CreateSnowball { snowball: self.next_id, human, x, y, trajectory }]);
            self.next_id += 1;
        } else {
            events.push(event);
        }
    }

    fn guest_event(&mut self, stage: &Stage, human: &Human) -> Option<GameEvent> {
        match self.roll(24) {
            0 | 1 => {
                let tile = |roll: u32| (3 + roll as i32) * TILE_WIDTH as i32;
                let (x, y) = (tile(self.roll(SIDE as u32 - 6)), tile(self.roll(SIDE as u32 - 6)));
                Some(GameEvent::MoveTarget { human: human.id, x, y })
            }
            2 if human.can_throw_snowballs() => {
                if human.is_bot() {
                    let snowman = stage.snowman()?.location;
                    let (x, y) = (snowman.x as i32, snowman.y as i32);
                    return Some(GameEvent::ThrowAtPosition { human: human.id, x, y, trajectory: Trajectory::DEFAULT });
                }
                let is_rival = |other: &&Human| {
                    let is_enemy = other.team != human.team || self.mode == GameMode::DeathMatch;
                    other.id != human.id && is_enemy && !other.is_stunned() && !other.is_defeated_bot()
                };
                let target = stage
                    .humans()
                    .filter(is_rival)
                    .min_by_key(|other| (other.location.x - human.location.x).abs() + (other.location.y - human.location.y).abs())?;
                Some(GameEvent::ThrowAtHuman { human: human.id, target: target.id, trajectory: Trajectory::DEFAULT })
            }
            3 if human.snowballs < 3 => Some(GameEvent::MakeSnowball { human: human.id }),
            _ => None,
        }
    }

    fn send_wave(&mut self, stage: &Stage, events: &mut Vec<GameEvent>) {
        let Some(snowman) = stage.snowman() else { return };
        if snowman.enemies_remaining > 0 || snowman.current_wave >= WAVES || self.turns % 10 != 0 {
            return;
        }
        let wave = snowman.current_wave + 1;
        events.push(GameEvent::SnowmanWave { snowman: SNOWMAN, wave, enemies: WAVE_ENEMIES });
        for index in 0..WAVE_ENEMIES {
            let look = LobbyPlayer { user_id: 0, name: "Snow bandit".into(), team: 2, ..player(2, self.mode) };
            let tile = TilePosition { x: 10 + index * 3, y: 1 };
            events.push(GameEvent::CreateBot(Box::new(human(FIRST_BOT + wave * 10 + index, &look, tile, 1))));
        }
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

fn status(arena: &Arena, turn: i32, events: Vec<GameEvent>) -> GameStatus {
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

fn write_offers(w: &mut Writer) {
    let packs = [("GET_SNOWWAR_TOKENS", 2), ("GET_SNOWWAR_TOKENS2", 15), ("GET_SNOWWAR_TOKENS3", 40)];
    w.int(packs.len() as i32);
    for (index, (pack, credits)) in packs.into_iter().enumerate() {
        GameTokenOffer { offer_id: 700 + index as i32, localization_id: pack.into(), credits, ..Default::default() }.write(w);
    }
}

fn send_scores(out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
    let is_weekly = name.contains("Weekly");
    let is_group = name.contains("Group");
    let mut next = || r.int().unwrap_or(0);
    let game_type = next();
    let offset = if is_weekly { next() } else { 0 };
    let first = next().max(1);
    let total = 64;
    let entry = |rank: i32| ScoreEntry {
        owner_id: if rank == 12 { OWN_USER } else { 2000 + rank },
        score: (total + 1 - rank) * 25,
        rank,
        name: if is_group { format!("Snow club {rank}") } else { format!("Player {rank}") },
        figure: if is_group { "b05114s06114".into() } else { GUESTS[rank as usize % GUESTS.len()].2.into() },
        gender: if is_group { "g" } else { "M" }.into(),
    };
    let mut entries: Vec<ScoreEntry> = (first..=(first + 49).min(total)).map(entry).collect();
    if is_group || !name.contains("Friends") {
        entries.push(entry(12));
    }
    let scores = ScoreList { entries, total, game_type };
    let week = ScoreWeek { year: 2030, week: 20 - offset, maximum_offset: 3, current_offset: offset, minutes_until_reset: 4000 };
    let favourite_group = OWN_USER;
    match name {
        "Game2GetFriendsLeaderboard" => out.send("Game2FriendsLeaderboard", |w| scores.write(w)),
        "Game2GetTotalLeaderboard" => out.send("Game2TotalLeaderboard", |w| scores.write(w)),
        "Game2GetTotalGroupLeaderboard" => out.send("Game2TotalGroupLeaderboard", |w| GroupScoreList { scores, favourite_group }.write(w)),
        "Game2GetWeeklyFriendsLeaderboard" => out.send("Game2WeeklyFriendsLeaderboard", |w| WeeklyScoreList { week, scores }.write(w)),
        "Game2GetWeeklyLeaderboard" => out.send("Game2WeeklyLeaderboard", |w| WeeklyScoreList { week, scores }.write(w)),
        _ => {
            let groups = GroupScoreList { scores, favourite_group };
            out.send("Game2WeeklyGroupLeaderboard", |w| WeeklyGroupScoreList { week, groups }.write(w))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::game_snowwar::{Phase, SnowWarGame};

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
