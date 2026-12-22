use super::*;
use crate::messages::Outgoing;

fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 1);
    write(&mut w);
    w.finish();
    out.split_off(6)
}

fn sent<T: Outgoing>(message: T) -> Vec<u8> {
    body(|w| message.write(w))
}

fn ints(values: &[i32]) -> Vec<u8> {
    body(|w| {
        values.iter().for_each(|value| {
            w.int(*value);
        });
    })
}

fn assert_round_trip<T: PartialEq + std::fmt::Debug>(
    value: &T,
    write: impl Fn(&T, &mut Writer),
    parse: impl Fn(&mut Reader) -> WireResult<T>,
) {
    let bytes = body(|w| write(value, w));
    let mut r = Reader::new(&bytes);
    assert_eq!(&parse(&mut r).unwrap(), value);
    assert_eq!(r.remaining(), 0);
}

fn player(user_id: i32, team: i32) -> LobbyPlayer {
    LobbyPlayer {
        user_id,
        name: format!("Pino{user_id}"),
        figure: "hd-180-1".into(),
        gender: "M".into(),
        team,
        skill_level: 4,
        total_score: 90,
        score_to_next_level: 120,
    }
}

fn human(bot: i32, team: i32) -> HumanData {
    HumanData {
        variables: HumanVariables { id: 9, x: 3200, y: 6400, bot, team, hit_points: 5, ..Default::default() },
        name: "Frosty".into(),
        mission: "brr".into(),
        figure: "hd-180-1".into(),
        gender: "M".into(),
    }
}

#[test]
fn the_directory_reads_the_modes_only_when_they_are_sent() {
    let old = GameDirectoryStatus::parse(&mut Reader::new(&ints(&[0, 30, 2, -1]))).unwrap();
    assert!(old.is_available() && old.has_unlimited_games());
    assert!(!old.death_match_enabled && !old.cooperative_enabled);
    let new = GameDirectoryStatus { free_games_left: 3, death_match_enabled: true, ..Default::default() };
    assert_round_trip(&new, GameDirectoryStatus::write, GameDirectoryStatus::parse);
}

#[test]
fn a_lobby_without_mode_takes_it_from_its_teams() {
    let lobby = |teams: i32| {
        let bytes = body(|w| {
            w.int(7).str("ice").int(0).int(10).int(teams).int(6).str("Pino1").int(3).int(1);
            player(1, 1).write(w);
        });
        GameLobby::parse(&mut Reader::new(&bytes)).unwrap()
    };
    assert_eq!(lobby(2).mode, GameMode::Teams);
    assert_eq!(lobby(1).mode, GameMode::DeathMatch);
    assert_eq!(lobby(2).players, [player(1, 1)]);
}

#[test]
fn a_lobby_skips_the_extra_pairs_before_its_mode() {
    let bytes = body(|w| {
        w.int(7).str("ice").int(0).int(10).int(2).int(6).str("Pino1").int(3).int(0);
        w.int(2).int(1).int(1).int(2).int(2).int(99).int(2);
    });
    let mut r = Reader::new(&bytes);
    assert_eq!(GameLobby::parse(&mut r).unwrap().mode, GameMode::Cooperative);
    assert_eq!(r.remaining(), 0);
    let lobby = GameLobby { players: vec![player(1, 1), player(2, 2)], mode: GameMode::DeathMatch, ..Default::default() };
    assert_round_trip(&lobby, GameLobby::write, GameLobby::parse);
}

#[test]
fn an_unknown_mode_is_refused() {
    assert_eq!(GameMode::from_wire(3), Err(WireError::Unsupported(3)));
    assert_eq!(SnowmanOutcome::from_wire(4), Err(WireError::Unsupported(4)));
}

#[test]
fn entering_the_arena_carries_the_level() {
    let bytes = body(|w| {
        w.int(0).int(10).int(2).int(1);
        ArenaPlayer { reference_id: 1, name: "Pino1".into(), figure: "hd".into(), gender: "F".into(), team: 2 }.write(w);
        w.int(3).int(2).str("00x\r000").int(1);
        w.str("block").int(50).int(1).int(1).int(1).int(2).int(3000).int(2).int(0).bool(false).int(0).str("1");
    });
    let arena = EnterArena::parse(&mut Reader::new(&bytes)).unwrap();
    assert_eq!((arena.teams, arena.mode, arena.players[0].team), (2, GameMode::Teams, 2));
    assert_eq!((arena.level.width, arena.level.height_map.as_str()), (3, "00x\r000"));
    let object = &arena.level.fuse_objects[0];
    assert_eq!((object.name.as_str(), object.y_dimension, object.height, object.data.state.as_str()), ("block", 2, 3000, "1"));
}

#[test]
fn objects_of_an_unknown_type_are_skipped() {
    let objects = [
        GameObject::Human(human(0, 1)),
        GameObject::Snowball(SnowballData { id: 2, thrower: 9, ..Default::default() }),
        GameObject::Machine(MachineData { id: 3, snowballs: 1, ..Default::default() }),
        GameObject::Pile(PileData { id: 4, fuse_object_id: 8, ..Default::default() }),
        GameObject::Tree(TreeData { id: 5, hits: 2, ..Default::default() }),
        GameObject::Snowman(SnowmanData { outcome: SnowmanOutcome::Destroyed, ..Default::default() }),
    ];
    let bytes = body(|w| {
        w.int(objects.len() as i32 + 1).int(77).int(1);
        objects.iter().for_each(|object| object.write(w));
    });
    assert_eq!(parse_objects(&mut Reader::new(&bytes)).unwrap(), objects);
}

#[test]
fn events_keep_their_subturn_and_order() {
    let trajectory = Trajectory::SHORT_LOB;
    let timed = |subturn: i32, event: GameEvent| TimedEvent { subturn, event };
    let status = GameStatus {
        turn: 12,
        checksum: -5,
        events: vec![
            timed(0, GameEvent::MoveTarget { human: 1, x: 3200, y: 0 }),
            timed(0, GameEvent::MakeSnowball { human: 2 }),
            timed(1, GameEvent::ThrowAtHuman { human: 1, target: 2, trajectory }),
            timed(1, GameEvent::CreateSnowball { snowball: 40, human: 1, x: 1, y: 2, trajectory }),
            timed(1, GameEvent::ThrowAtPosition { human: 1, x: 5, y: 6, trajectory }),
            timed(2, GameEvent::MachineCreatesSnowball { machine: 3 }),
            timed(2, GameEvent::TakeFromMachine { human: 1, machine: 3 }),
            timed(2, GameEvent::SnowmanWave { snowman: 6, wave: 2, enemies: 4 }),
            timed(2, GameEvent::CreateBot(Box::new(human(1, 2)))),
            timed(2, GameEvent::SnowmanFinish { snowman: 6, outcome: SnowmanOutcome::Defended }),
            timed(2, GameEvent::HumanLeft { human: 1 }),
        ],
    };
    assert_round_trip(&status, GameStatus::write, GameStatus::parse);
    let full = FullGameStatus { remaining_seconds: 60, duration_seconds: 120, teams: 2, status, ..Default::default() };
    assert_round_trip(&full, FullGameStatus::write, FullGameStatus::parse);
}

#[test]
fn a_bot_must_be_an_enemy_without_account() {
    let parse = |bot: HumanData| {
        let events = [TimedEvent { subturn: 0, event: GameEvent::CreateBot(Box::new(bot)) }];
        events::parse_timed_events(&mut Reader::new(&body(|w| events::write_timed_events(w, &events))))
    };
    assert!(parse(human(1, 2)).is_ok());
    assert!(parse(human(1, 1)).is_err());
    assert!(parse(human(0, 2)).is_err());
}

#[test]
fn the_ending_reads_teams_and_highlights() {
    let stats = PlayerStats { score: 12, kills: 2, ..Default::default() };
    let member = TeamPlayer { name: "Pino1".into(), user_id: 1, score: 12, stats, ..Default::default() };
    let ending = GameEnding {
        seconds_to_next_state: 20,
        result: GameResult { death_match: true, result: 2, winner_id: 1 },
        teams: vec![TeamScore { team: 1, score: 12, players: vec![member] }],
        highlights: GameHighlights { most_kills_player: 1, most_hits_player: 2 },
        mode: GameMode::Cooperative,
        snowman: SnowmanOutcome::Defended,
    };
    assert!(ending.result.is_tie());
    assert_round_trip(&ending, GameEnding::write, GameEnding::parse);
    let mut bytes = body(|w| ending.write(w));
    bytes.truncate(bytes.len() - 8);
    let old = GameEnding::parse(&mut Reader::new(&bytes)).unwrap();
    assert_eq!((old.mode, old.snowman), (GameMode::DeathMatch, SnowmanOutcome::Pending));
}

#[test]
fn stage_messages_round_trip() {
    let loading = StageStillLoading { percentage: 40, finished_players: vec![3, 4] };
    assert_round_trip(&loading, StageStillLoading::write, StageStillLoading::parse);
    let starting = StageStarting { countdown: 5, objects: vec![GameObject::Human(human(0, 2))], ..Default::default() };
    assert_round_trip(&starting, StageStarting::write, StageStarting::parse);
    let joined = UserJoinedGame { player: player(4, 2), switched_team: true };
    assert_round_trip(&joined, UserJoinedGame::write, UserJoinedGame::parse);
    assert_eq!(PlayerExitedArena::parse(&mut Reader::new(&ints(&[8, 3]))).unwrap(), PlayerExitedArena { user_id: 8, object_id: 3 });
}

#[test]
fn score_lists_carry_their_week_and_group() {
    let entry = ScoreEntry { owner_id: 5, score: 300, rank: 1, name: "Penguins".into(), figure: "b01".into(), gender: "g".into() };
    assert!(entry.is_group());
    let scores = ScoreList { entries: vec![entry], total: 80, game_type: 0 };
    let week = ScoreWeek { year: 2030, week: 4, maximum_offset: 3, current_offset: 1, minutes_until_reset: 50 };
    let groups = GroupScoreList { scores: scores.clone(), favourite_group: 5 };
    assert_round_trip(&groups, GroupScoreList::write, GroupScoreList::parse);
    assert_round_trip(&WeeklyScoreList { week, scores }, WeeklyScoreList::write, WeeklyScoreList::parse);
    assert_round_trip(&WeeklyGroupScoreList { week, groups }, WeeklyGroupScoreList::write, WeeklyGroupScoreList::parse);
}

#[test]
fn rewards_and_winners_read_in_order() {
    let bytes = body(|w| {
        w.int(0).int(1).str("b").str("SNOW1").int(600).bool(true);
    });
    let reward = WeeklyGameReward::parse(&mut Reader::new(&bytes)).unwrap();
    assert_eq!((reward.products[0].extra.as_str(), reward.minutes_until_next_week, reward.rewarding), ("SNOW1", 600, true));
    let bytes = body(|w| {
        w.int(0).int(1).str("Pino1").str("hd").str("M").int(2).int(70);
    });
    let winners = WeeklyRewardWinners::parse(&mut Reader::new(&bytes)).unwrap().winners;
    assert_eq!((winners[0].rank, winners[0].score), (2, 70));
}

#[test]
fn token_offers_and_errors_parse() {
    let offer = GameTokenOffer { offer_id: 3, localization_id: "GET_SNOWWAR_TOKENS".into(), credits: 2, ..Default::default() };
    assert_round_trip(&offer, GameTokenOffer::write, GameTokenOffer::parse);
    let join = |reason: i32| JoinGameError::parse(&mut Reader::new(&ints(&[reason]))).unwrap();
    assert_eq!([join(6), join(7)], [JoinGameError::ActiveInstance; 2]);
    assert_eq!([join(8), join(2), join(4)], [JoinGameError::NoFreeGamesLeft, JoinGameError::DuplicateMachine, JoinGameError::Other(4)]);
    assert_eq!(EnterArenaError::parse(&mut Reader::new(&ints(&[1]))).unwrap(), EnterArenaError::AlreadyStarted);
}

#[test]
fn composers_write_the_expected_values() {
    assert_eq!(sent(QuickJoinGame(GameMode::Teams)), ints(&[]));
    assert_eq!(sent(QuickJoinGame(GameMode::DeathMatch)), ints(&[1]));
    assert_eq!(sent(QuickJoinGame(GameMode::Cooperative)), ints(&[2, 2]));
    assert_eq!(sent(ExitGame { return_to_room: true }), [1]);
    assert_eq!(sent(SetMoveTarget { x: 3200, y: 6400, turn: 8, subturn: 2 }), ints(&[3200, 6400, 8, 2]));
    let trajectory = Trajectory::LONG_LOB;
    assert_eq!(sent(ThrowSnowballAtHuman { human: 4, trajectory, turn: 8, subturn: 1 }), ints(&[4, 2, 8, 1]));
    assert_eq!(sent(ThrowSnowballAtPosition { x: 5, y: 6, trajectory, turn: 8, subturn: 1 }), ints(&[5, 6, 2, 8, 1]));
    assert_eq!(
        sent(GetWeeklyScores { game_type: 0, week_offset: 1, start_rank: -1, direction: 0, view_size: 8, window_size: 50 }).len(),
        24
    );
}
