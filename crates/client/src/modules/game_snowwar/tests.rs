use proto::messages::games::*;
use proto::wire::{Reader, Writer};

use crate::engine::Engine;
use crate::host::{Event, Modifiers, Settings, ToolbarIcon};

use super::*;

fn feed(engine: &mut Engine, name: &str, write: impl FnOnce(&mut Writer)) {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    write(&mut w);
    w.finish();
    engine.modules.packet(&mut engine.state, name, &out[6..]);
}

fn sent(engine: &mut Engine) -> Vec<&'static str> {
    let mut out = Vec::new();
    engine.modules.bus.outbox.drain(|name, _| out.push(name));
    out
}

fn engine() -> Engine {
    let mut engine = Engine::new(Settings::default(), |modules| {
        modules.register::<SnowWarGame>();
    });
    engine.modules.load(&mut engine.state, "game_snowwar").unwrap();
    engine
}

fn lobby(mode: GameMode) -> GameLobby {
    let player = |user_id: i32, team: i32| LobbyPlayer { user_id, team, skill_level: user_id, ..Default::default() };
    GameLobby { teams: 2, field_type: 8, maximum_players: 4, players: vec![player(1, 1), player(2, 2)], mode, ..Default::default() }
}

fn directory(engine: &mut Engine) {
    let status = GameDirectoryStatus { games_played: 1, free_games_left: 3, ..Default::default() };
    feed(engine, "Game2GameDirectoryStatus", |w| status.write(w));
}

fn enter(engine: &mut Engine) {
    feed(engine, "Game2GameStarted", |w| lobby(GameMode::Teams).write(w));
    feed(engine, "Game2EnterArena", |w| {
        w.int(0).int(8).int(2).int(0).int(4).int(2).str("0000\r0000").int(0).int(0);
    });
}

fn start(engine: &mut Engine) {
    enter(engine);
    feed(engine, "Game2StageLoad", |w| {
        w.int(0);
    });
    let human = |id: i32, x: i32, team: i32| {
        let variables = HumanVariables {
            id,
            x: x * 3200,
            tile_x: x,
            next_tile_x: x,
            move_target_x: x * 3200,
            hit_points: 5,
            snowballs: 3,
            team,
            user_id: id - 10,
            ..Default::default()
        };
        GameObject::Human(HumanData { variables, ..Default::default() })
    };
    let stage = StageStarting { countdown: 5, objects: vec![human(10, 0, 1), human(12, 3, 2)], ..Default::default() };
    feed(engine, "Game2StageStarting", |w| stage.write(w));
}

fn end(engine: &mut Engine) {
    let member = |user_id: i32| TeamPlayer { user_id, ..Default::default() };
    let team = |team: i32| TeamScore { team, score: 1, players: vec![member(team)] };
    let ending = GameEnding { seconds_to_next_state: 10, teams: vec![team(1), team(2)], ..Default::default() };
    feed(engine, "Game2GameEnding", |w| ending.write(w));
}

#[test]
fn the_toolbar_icon_asks_for_the_directory_and_toggles_the_window() {
    let mut engine = engine();
    assert!(engine.state.snow_war.is_idle());
    engine.modules.emit(&mut engine.state, Event::Toolbar(ToolbarIcon::Games));
    assert_eq!(sent(&mut engine), ["Game2CheckGameDirectoryStatus", "GetSnowWarGameTokensOffer"]);
    directory(&mut engine);
    assert_eq!(engine.state.snow_war.main_window, Some(MainWindow { is_visible: true, page: Page::Directory }));
    directory(&mut engine);
    assert_eq!(engine.state.snow_war.main_window, Some(MainWindow { is_visible: false, page: Page::Directory }));
}

#[test]
fn only_enabled_modes_can_be_joined() {
    let mut engine = engine();
    directory(&mut engine);
    let state = &mut engine.state.snow_war;
    state.play(&mut engine.modules.bus);
    state.select_mode(GameMode::DeathMatch, &mut engine.modules.bus);
    state.play(&mut engine.modules.bus);
    assert_eq!(sent(&mut engine), ["Game2QuickJoinGame"]);
}

#[test]
fn the_lobby_keeps_its_players_and_counts_down() {
    let mut engine = engine();
    feed(&mut engine, "Game2GameCreated", |w| lobby(GameMode::Teams).write(w));
    feed(&mut engine, "Game2UserLeftGame", |w| {
        w.int(2);
    });
    feed(&mut engine, "Game2InArenaQueue", |w| {
        w.int(4);
    });
    let lobby = engine.state.snow_war.lobby.as_ref().unwrap();
    assert_eq!((lobby.players.len(), lobby.notice()), (1, LobbyNotice::QueuePosition(4)));
    feed(&mut engine, "Game2StartCounter", |w| {
        w.int(3);
    });
    engine.modules.update(&mut engine.state, 1.5);
    assert_eq!(engine.state.snow_war.lobby.as_ref().unwrap().notice(), LobbyNotice::StartsIn(2));
}

#[test]
fn a_match_keeps_the_room_and_hides_the_windows_of_the_hotel() {
    let mut engine = engine();
    assert!(!engine.state.snow_war.takes_screen());
    start(&mut engine);
    assert!(engine.state.snow_war.takes_screen() && engine.state.snow_war.shows_chat_input());
    assert!(super::is_shown_in_game("game_room") && !super::is_touched_in_game("game_room"));
    assert!(super::is_touched_in_game("game_snowwar_hud") && !super::is_shown_in_game("client_toolbar"));
}

#[test]
fn a_match_goes_from_loading_to_running() {
    let mut engine = engine();
    start(&mut engine);
    let session = &engine.state.snow_war;
    assert_eq!(session.phase, Phase::StageStarting);
    assert!(session.is_in_arena() && session.loading.is_none() && session.main_window.is_none());
    assert_eq!(session.playing.as_ref().unwrap().game.own_id(), Some(10));
    let (session, bus) = (&mut engine.state.snow_war, &mut engine.modules.bus);
    session.stage_is_ready(bus);
    assert_eq!(sent(&mut engine), ["Game2LoadStageReady"]);
    let (session, bus) = (&mut engine.state.snow_war, &mut engine.modules.bus);
    session.click_human(12, Modifiers::default(), bus);
    assert_eq!(sent(&mut engine), [""; 0]);
    feed(&mut engine, "Game2StageRunning", |w| {
        w.int(60);
    });
    let (session, bus) = (&mut engine.state.snow_war, &mut engine.modules.bus);
    session.click_tile(snowwar::TilePosition { x: 1, y: 1 }, Modifiers::default(), bus);
    session.click_human(12, Modifiers::default(), bus);
    session.press_snowball_button(bus);
    assert_eq!(sent(&mut engine), ["Game2SetUserMoveTarget", "Game2ThrowSnowballAtHuman", "Game2MakeSnowball"]);
}

#[test]
fn a_wrong_checksum_asks_for_the_whole_state() {
    let mut engine = engine();
    start(&mut engine);
    feed(&mut engine, "Game2StageRunning", |w| {
        w.int(60);
    });
    sent(&mut engine);
    feed(&mut engine, "Game2GameStatus", |w| GameStatus { turn: 0, checksum: 5, events: Vec::new() }.write(w));
    for _ in 0..3 {
        engine.modules.update(&mut engine.state, 0.055);
    }
    assert_eq!(sent(&mut engine), ["Game2RequestFullStatusUpdate"]);
}

#[test]
fn a_rematch_returns_to_the_lobby_inside_the_results() {
    let mut engine = engine();
    start(&mut engine);
    end(&mut engine);
    sent(&mut engine);
    engine.state.snow_war.directory.free_games_left = 2;
    engine.state.snow_war.ask_for_rematch(&mut engine.modules.bus);
    feed(&mut engine, "Game2PlayerRematches", |w| {
        w.int(1);
    });
    feed(&mut engine, "Game2GameRejoin", |w| {
        w.int(-1);
    });
    let results = engine.state.snow_war.results.as_ref().unwrap();
    assert_eq!((results.state, results.players.len()), (ResultsState::Waiting, 1));
    feed(&mut engine, "Game2GameCreated", |w| lobby(GameMode::Teams).write(w));
    let session = &engine.state.snow_war;
    let results = session.results.as_ref().unwrap();
    assert_eq!((session.phase, results.state, results.lobby_players.len()), (Phase::Rejoining, ResultsState::Lobby, 2));
    enter(&mut engine);
    assert!(engine.state.snow_war.playing.is_some() && engine.state.snow_war.results.is_none());
}

#[test]
fn leaving_the_results_returns_to_the_previous_room() {
    let mut engine = engine();
    start(&mut engine);
    end(&mut engine);
    feed(&mut engine, "Game2GameRejoin", |w| {
        w.int(42);
    });
    assert_eq!(engine.state.snow_war.results.as_ref().unwrap().state, ResultsState::AfterGame);
    sent(&mut engine);
    engine.state.snow_war.leave_results(&mut engine.modules.bus);
    assert_eq!(sent(&mut engine).last(), Some(&"GetGuestRoom"));
    let session = &engine.state.snow_war;
    assert!(session.playing.is_none() && session.arena.is_none() && session.results.is_none() && !session.is_in_arena());
}

#[test]
fn messages_out_of_place_are_harmless() {
    let mut engine = engine();
    for name in packets::PACKETS {
        engine.modules.packet(&mut engine.state, name, &[]);
        let mut r = Reader::new(&[]);
        assert!(r.int().is_err());
    }
    engine.modules.update(&mut engine.state, 0.1);
    assert!(engine.state.snow_war.playing.is_none());
}
