use framework::Bus;
use proto::messages::games::{
    AccountGameStatus, CheckGameDirectoryStatus, EnterArena, ExitGame, FullGameStatus, GameChat, GameChatFromPlayer, GameDirectoryStatus,
    GameEnding, GameLevel, GameLobby, GameMode, GameStatus, GetAccountGameStatus, GetGameTokenOffers, LeaveGame, LoadStageReady,
    LobbyPlayer, PlayAgain, PurchaseGameTokens, QuickJoinGame, SNOW_WAR_GAME_TYPE, SnowmanOutcome, StageStarting, StageStillLoading,
};
use snowwar::{GhostMode, TilePosition};

use super::countdown::Countdown;
use super::directory::{Directory, TokenPack};
use super::event::{ArenaChat, ArenaChatKind, SnowWarEvent};
use super::lobby::{Loading, Lobby, add_player};
use super::playing::{Match, Pace};
use super::results::{Results, ResultsState};
use super::scores::{Board, Scores, Sizes};
use super::{emit, play, post};
use crate::host::{Client, Event, Modifiers};
use crate::modules::game_sound::{Cue, SoundRequest};

const STAGE_READY_PERCENTAGE: i32 = 100;
const FIRST_TEAM: i32 = 1;
const CHAT_OFFSET: i32 = 300;
const FIRST_TEAM_CHAT_COLOR: u32 = 0x0000FF;
const SECOND_TEAM_CHAT_COLOR: u32 = 0xFF0000;
const MODE_WITHOUT_GAMES: &str = "gameFramework.onPlay.clicked.frontView";
const TOKENS_CLICKED_AFTER_GAME: &str = "gameFramework.buyTokens.clicked.rematchView";
const TOKENS_CLICKED: &str = "gameFramework.buyTokens.clicked.frontView";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Inactive,
    GameStarting,
    StageLoading,
    StageStarting,
    StageRunning,
    StageEnding,
    GameOver,
    Rejoining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Directory,
    Lobby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainWindow {
    pub is_visible: bool,
    pub page: Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveNotice {
    Send,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCenter {
    Enabled,
    Disabled,
}

#[derive(Debug)]
pub struct ArenaField {
    pub field_type: i32,
    pub level: GameLevel,
}

#[derive(Debug, Default)]
pub struct SnowWar {
    pub phase: Phase,
    pub mode: GameMode,
    pub directory: Directory,
    pub main_window: Option<MainWindow>,
    pub lobby: Option<Lobby>,
    pub loading: Option<Loading>,
    pub arena: Option<ArenaField>,
    pub playing: Option<Box<Match>>,
    pub results: Option<Box<Results>>,
    pub scores: Option<Box<Scores>>,
    pub(super) players: Vec<LobbyPlayer>,
    room_before_game: Option<i32>,
    has_arena_session: bool,
    waits_for_rematch: bool,
    was_promoted: bool,
}

impl SnowWar {
    pub fn is_idle(&self) -> bool {
        self.phase == Phase::Inactive && self.main_window.is_none() && self.directory.block.is_none()
    }

    pub fn is_in_arena(&self) -> bool {
        self.has_arena_session
    }

    pub fn shows_chat_input(&self) -> bool {
        self.has_arena_session && self.results.as_ref().is_none_or(|results| results.state != ResultsState::AfterGame)
    }

    pub fn takes_screen(&self) -> bool {
        self.has_arena_session || self.loading.is_some() || self.results.is_some()
    }

    pub fn is_starting(&self) -> bool {
        self.phase == Phase::StageStarting
    }

    pub fn is_running(&self) -> bool {
        self.phase == Phase::StageRunning
    }

    pub fn is_game_starting(&self) -> bool {
        matches!(self.phase, Phase::GameStarting | Phase::Rejoining)
    }

    pub fn is_lobby_open(&self) -> bool {
        self.main_window.is_some_and(|window| window.page == Page::Lobby)
    }

    pub fn open_from_toolbar(&self, bus: &mut Bus<Client>) {
        post(bus, &CheckGameDirectoryStatus {});
        post(bus, &GetGameTokenOffers {});
    }

    pub(super) fn update(&mut self, dt: f32, bus: &mut Bus<Client>) {
        let now = bus.time;
        if self.directory.tick(now) {
            emit(bus, SnowWarEvent::DirectoryChanged);
        }
        if self.lobby.as_mut().and_then(|lobby| lobby.countdown.as_mut()).is_some_and(|countdown| countdown.tick(now)) {
            emit(bus, SnowWarEvent::LobbyChanged);
        }
        if self.results.as_mut().and_then(|results| results.countdown.as_mut()).is_some_and(|countdown| countdown.tick(now)) {
            emit(bus, SnowWarEvent::ResultsChanged);
        }
        let pace = match self.phase {
            Phase::StageStarting => Pace::Starting,
            Phase::StageRunning => Pace::Running,
            _ => return,
        };
        if let Some(playing) = &mut self.playing {
            playing.advance(dt, pace, bus);
        }
    }

    pub(super) fn receive_directory(&mut self, status: &GameDirectoryStatus, bus: &mut Bus<Client>) {
        self.directory.update_modes(status);
        if !status.is_available() {
            emit(bus, SnowWarEvent::DirectoryChanged);
            return;
        }
        self.block_player(status.block_seconds, bus);
        self.directory.games_played = Some(status.games_played);
        self.toggle_main_window(bus);
        self.set_games_left(status.free_games_left, status.has_unlimited_games(), bus);
    }

    pub(super) fn receive_account(&mut self, status: &AccountGameStatus, bus: &mut Bus<Client>) {
        if status.game_type == SNOW_WAR_GAME_TYPE {
            self.set_games_left(status.free_games_left, status.has_unlimited_games(), bus);
        }
    }

    fn set_games_left(&mut self, games: i32, unlimited: bool, bus: &mut Bus<Client>) {
        self.directory.has_unlimited_games = unlimited;
        self.directory.free_games_left = games;
        if self.results.is_some() {
            emit(bus, SnowWarEvent::ResultsChanged);
        }
        emit(bus, SnowWarEvent::DirectoryChanged);
    }

    pub(super) fn block_player(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        self.directory.block_for(seconds, bus.time);
        emit(bus, SnowWarEvent::DirectoryChanged);
    }

    pub(super) fn subscription_changed(&mut self, center: GameCenter, bus: &mut Bus<Client>) {
        self.request_account_status(bus);
        if !self.is_lobby_open() && center == GameCenter::Disabled {
            self.show_directory_if_open(bus);
        }
    }

    fn request_account_status(&self, bus: &mut Bus<Client>) {
        post(bus, &GetAccountGameStatus { game_type: SNOW_WAR_GAME_TYPE });
    }

    pub(super) fn takes_promotion(&mut self) -> bool {
        let is_new_player = self.directory.games_played == Some(0) && !self.was_promoted;
        self.was_promoted |= is_new_player;
        is_new_player
    }

    fn toggle_main_window(&mut self, bus: &mut Bus<Client>) {
        match &mut self.main_window {
            Some(window) => window.is_visible = !window.is_visible,
            None => self.main_window = Some(MainWindow { is_visible: true, page: Page::Directory }),
        }
        emit(bus, SnowWarEvent::MainWindowChanged);
    }

    fn show_directory_if_open(&mut self, bus: &mut Bus<Client>) {
        if let Some(window) = &mut self.main_window {
            window.page = Page::Directory;
            emit(bus, SnowWarEvent::MainWindowChanged);
        }
    }

    pub fn close_main_window(&mut self, notice: LeaveNotice, bus: &mut Bus<Client>) {
        if self.is_lobby_open() && notice == LeaveNotice::Send {
            post(bus, &LeaveGame {});
        }
        self.lobby = None;
        if self.main_window.take().is_some() {
            emit(bus, SnowWarEvent::MainWindowChanged);
        }
    }

    pub fn cancel_lobby(&mut self, center: GameCenter, bus: &mut Bus<Client>) {
        post(bus, &LeaveGame {});
        if let Some(lobby) = &mut self.lobby {
            lobby.countdown = None;
            lobby.queue_position = None;
        }
        match center {
            GameCenter::Enabled => self.close_main_window(LeaveNotice::Send, bus),
            GameCenter::Disabled => self.show_directory_if_open(bus),
        }
    }

    pub fn select_mode(&mut self, mode: GameMode, bus: &mut Bus<Client>) {
        self.directory.selected_mode = mode;
        emit(bus, SnowWarEvent::DirectoryChanged);
    }

    pub fn play(&mut self, bus: &mut Bus<Client>) {
        if self.directory.blocked_seconds() > 0 {
            return;
        }
        if self.directory.has_games_left() {
            self.quick_join(self.directory.selected_mode, bus);
        } else {
            self.buy_tokens(TokenPack::Small, bus);
            self.log(MODE_WITHOUT_GAMES, bus);
        }
    }

    fn quick_join(&self, mode: GameMode, bus: &mut Bus<Client>) {
        if self.directory.is_enabled(mode) {
            post(bus, &QuickJoinGame(mode));
        }
    }

    pub fn click_token_pack(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        self.buy_tokens(pack, bus);
        self.log(TOKENS_CLICKED, bus);
    }

    pub fn buy_more_games(&self, bus: &mut Bus<Client>) {
        self.buy_tokens(TokenPack::Small, bus);
        self.log(TOKENS_CLICKED_AFTER_GAME, bus);
    }

    fn buy_tokens(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        match self.directory.token_offer(pack) {
            Some(offer) => emit(bus, SnowWarEvent::TokenPurchaseRequested(offer.clone())),
            None => post(bus, &GetGameTokenOffers {}),
        }
    }

    pub fn purchase_tokens(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        if let Some(offer) = self.directory.token_offer(pack) {
            post(bus, &PurchaseGameTokens { offer_id: offer.offer_id });
        }
    }

    pub fn log(&self, action: &str, bus: &mut Bus<Client>) {
        let games = self.directory.free_games_left;
        bus.outbox.send("EventLog", |w| {
            w.str("GameFramework").str("SnowStorm").str(action).str("").int(games);
        });
    }

    pub(super) fn create_lobby(&mut self, lobby: GameLobby, bus: &mut Bus<Client>) {
        self.set_mode(lobby.mode);
        if self.phase == Phase::GameOver {
            self.waits_for_rematch = true;
        }
        if let Some(results) = &mut self.results {
            if self.phase != Phase::Rejoining {
                settle_results(results, self.waits_for_rematch);
                self.phase = Phase::Rejoining;
                self.waits_for_rematch = false;
            }
            results.open_lobby(&lobby);
            emit(bus, SnowWarEvent::ResultsChanged);
            return;
        }
        self.phase = Phase::Inactive;
        let mut opened = Lobby::new(&lobby);
        if let Some(previous) = self.lobby.take() {
            opened.countdown = previous.countdown;
            opened.queue_position = previous.queue_position;
        }
        lobby.players.into_iter().for_each(|player| add_player(&mut opened.players, player));
        self.lobby = Some(opened);
        let is_visible = self.main_window.is_none_or(|window| window.is_visible);
        self.main_window = Some(MainWindow { is_visible, page: Page::Lobby });
        emit(bus, SnowWarEvent::MainWindowChanged);
    }

    fn rejoining_results(&mut self) -> Option<&mut Results> {
        self.results.as_deref_mut().filter(|_| self.phase == Phase::Rejoining)
    }

    pub(super) fn user_joined(&mut self, player: LobbyPlayer, bus: &mut Bus<Client>) {
        if let Some(results) = self.rejoining_results() {
            results.join(player);
            emit(bus, SnowWarEvent::ResultsChanged);
            return;
        }
        self.phase = Phase::Inactive;
        if let Some(lobby) = &mut self.lobby {
            add_player(&mut lobby.players, player);
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(super) fn user_left(&mut self, user_id: i32, bus: &mut Bus<Client>) {
        if let Some(results) = self.rejoining_results() {
            results.leave(user_id);
            emit(bus, SnowWarEvent::ResultsChanged);
            return;
        }
        self.phase = Phase::Inactive;
        if let Some(lobby) = &mut self.lobby {
            lobby.players.retain(|player| player.user_id != user_id);
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(super) fn start_countdown(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        let now = bus.time;
        if let Some(results) = self.rejoining_results() {
            results.start_countdown(seconds, now);
            emit(bus, SnowWarEvent::ResultsChanged);
        } else if let Some(lobby) = &mut self.lobby {
            lobby.countdown = Some(Countdown::new(seconds, now));
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(super) fn stop_countdown(&mut self, bus: &mut Bus<Client>) {
        if let Some(results) = self.rejoining_results() {
            results.wait_for_players();
            self.waits_for_rematch = true;
            emit(bus, SnowWarEvent::ResultsChanged);
        } else if let Some(lobby) = &mut self.lobby {
            lobby.countdown = None;
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(super) fn queue_at(&mut self, position: i32) {
        if let Some(lobby) = &mut self.lobby {
            lobby.queue_position = Some(position);
        }
    }

    pub(super) fn start_game(&mut self, lobby: GameLobby, bus: &mut Bus<Client>) {
        self.set_mode(lobby.mode);
        self.phase = Phase::GameStarting;
        self.waits_for_rematch = false;
        self.close_results(bus);
        self.loading = Some(Loading::new(&lobby));
        self.players = lobby.players;
        emit(bus, SnowWarEvent::LoadingOpened);
    }

    pub(super) fn update_loading(&mut self, status: &StageStillLoading, bus: &mut Bus<Client>) {
        if let Some(loading) = &mut self.loading {
            self.phase = Phase::StageLoading;
            loading.pending_players.retain(|player| !status.finished_players.contains(player));
            emit(bus, SnowWarEvent::LoadingChanged);
        }
    }

    pub fn leave_loading(&mut self, bus: &mut Bus<Client>) {
        self.leave_arena(bus);
        post(bus, &ExitGame { return_to_room: true });
        self.return_to_room(bus);
        self.close_loading(bus);
    }

    fn return_to_room(&self, bus: &mut Bus<Client>) -> bool {
        let Some(room_id) = self.room_before_game else { return false };
        bus.outbox.send("GetGuestRoom", |w| {
            w.int(room_id).int(0).int(1);
        });
        true
    }

    fn close_loading(&mut self, bus: &mut Bus<Client>) {
        if self.loading.take().is_some() {
            emit(bus, SnowWarEvent::LoadingClosed);
        }
    }

    fn close_results(&mut self, bus: &mut Bus<Client>) {
        if self.results.take().is_some() {
            emit(bus, SnowWarEvent::ResultsClosed);
        }
    }

    pub(super) fn enter_arena(&mut self, entered: EnterArena, own_user: i32, ghost: GhostMode, bus: &mut Bus<Client>) {
        let EnterArena { field_type, teams, level, mode, .. } = entered;
        let is_new = self.playing.is_none();
        if is_new {
            self.mode = mode;
        }
        self.playing = Some(Box::new(Match::new(&level, self.mode, teams, own_user, ghost)));
        self.arena = Some(ArenaField { field_type, level });
        if is_new {
            self.end_arena_session(bus);
            self.has_arena_session = true;
        }
        emit(bus, SnowWarEvent::ArenaEntered);
        self.close_main_window(LeaveNotice::Skip, bus);
    }

    pub(super) fn load_stage(&mut self, bus: &mut Bus<Client>) {
        if self.arena.is_some() {
            emit(bus, SnowWarEvent::StageLoad);
        }
    }

    pub fn stage_is_ready(&self, bus: &mut Bus<Client>) {
        if self.playing.is_some() {
            post(bus, &LoadStageReady { percentage: STAGE_READY_PERCENTAGE });
        }
    }

    pub(super) fn start_stage(&mut self, stage: StageStarting, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.game.start(stage.objects);
            playing.dispatch_effects(bus);
        }
        if self.arena.is_some() {
            self.close_loading(bus);
            play(bus, Cue::IgCountdown);
            self.phase = Phase::StageStarting;
            emit(bus, SnowWarEvent::StageStarting { countdown: stage.countdown });
        }
    }

    pub(super) fn run_stage(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.game.restart_clock();
            if seconds > 0 {
                playing.stage_seconds = seconds;
            }
        }
        if seconds > 0 {
            self.phase = Phase::StageRunning;
            emit(bus, SnowWarEvent::StageRunning { seconds });
        } else {
            self.phase = Phase::StageEnding;
            emit(bus, SnowWarEvent::StageEnding);
        }
    }

    pub(super) fn end_stage(&mut self, seconds_to_next_state: i32, bus: &mut Bus<Client>) {
        if seconds_to_next_state == 0 {
            self.reset_game(bus);
            emit(bus, SnowWarEvent::StageEnding);
        }
    }

    pub(super) fn end_game(&mut self, ending: GameEnding, bus: &mut Bus<Client>) {
        self.set_mode(ending.mode);
        self.phase = Phase::GameOver;
        self.close_main_window(LeaveNotice::Skip, bus);
        self.close_loading(bus);
        self.results = Some(Box::new(Results::new(ending, bus.time)));
        if !self.directory.has_unlimited_games {
            self.request_account_status(bus);
        }
        emit(bus, SnowWarEvent::ResultsOpened);
    }

    pub(super) fn rejoin(&mut self, room_before_game: i32, bus: &mut Bus<Client>) {
        self.phase = if self.waits_for_rematch { Phase::Rejoining } else { Phase::GameOver };
        self.room_before_game = Some(room_before_game).filter(|room| *room > -1);
        if let Some(results) = &mut self.results {
            settle_results(results, self.waits_for_rematch);
            self.waits_for_rematch = false;
            emit(bus, SnowWarEvent::ResultsChanged);
        }
    }

    pub(super) fn player_rematches(&mut self, user_id: i32, bus: &mut Bus<Client>) {
        if let Some(results) = &mut self.results {
            results.rematches(user_id);
            emit(bus, SnowWarEvent::ResultsChanged);
        }
    }

    pub fn ask_for_rematch(&mut self, bus: &mut Bus<Client>) {
        if !self.directory.has_games_left() {
            self.buy_more_games(bus);
            return;
        }
        if let Some(results) = &mut self.results {
            results.state = ResultsState::PendingRematch;
            self.waits_for_rematch = true;
            post(bus, &PlayAgain {});
            emit(bus, SnowWarEvent::ResultsChanged);
        }
    }

    pub fn play_again(&self, bus: &mut Bus<Client>) {
        self.quick_join(self.mode, bus);
    }

    pub fn leave_results(&mut self, bus: &mut Bus<Client>) {
        let Some(state) = self.results.as_ref().map(|results| results.state) else { return };
        self.leave_arena(bus);
        match state {
            ResultsState::Lobby | ResultsState::Waiting => {
                post(bus, &LeaveGame {});
                self.return_to_room(bus);
            }
            ResultsState::AfterGame if self.return_to_room(bus) => {}
            _ => post(bus, &ExitGame { return_to_room: true }),
        }
    }

    pub fn exit_match(&mut self, bus: &mut Bus<Client>) {
        post(bus, &ExitGame { return_to_room: true });
        self.reset_game(bus);
        self.reset_arena(bus);
    }

    pub(super) fn cancel_game(&mut self, bus: &mut Bus<Client>) {
        self.reset(bus);
    }

    fn leave_arena(&mut self, bus: &mut Bus<Client>) {
        self.reset(bus);
        self.arena_session_ended(bus);
    }

    fn reset(&mut self, bus: &mut Bus<Client>) {
        self.reset_game(bus);
        self.reset_arena(bus);
        self.close_loading(bus);
        self.close_results(bus);
        self.players.clear();
        self.show_directory_if_open(bus);
    }

    fn reset_game(&mut self, bus: &mut Bus<Client>) {
        self.phase = Phase::StageEnding;
        self.playing = None;
        bus.emit(Event::Sound(SoundRequest::Stop(Cue::SwWalk)));
        self.request_account_status(bus);
    }

    fn reset_arena(&mut self, bus: &mut Bus<Client>) {
        self.end_arena_session(bus);
        if self.arena.take().is_some() {
            emit(bus, SnowWarEvent::ArenaLeft);
        }
    }

    fn end_arena_session(&mut self, bus: &mut Bus<Client>) {
        if std::mem::take(&mut self.has_arena_session) {
            self.arena_session_ended(bus);
        }
    }

    fn arena_session_ended(&mut self, bus: &mut Bus<Client>) {
        if !self.is_game_starting() {
            self.reset(bus);
        }
    }

    fn set_mode(&mut self, mode: GameMode) {
        self.mode = mode;
        if let Some(playing) = &mut self.playing {
            playing.game.set_mode(mode);
        }
    }

    pub(super) fn receive_status(&mut self, status: GameStatus) {
        if let Some(playing) = &mut self.playing {
            playing.receive(status);
        }
    }

    pub(super) fn receive_full_status(&mut self, full: FullGameStatus) {
        if let Some(playing) = &mut self.playing {
            self.mode = full.mode;
            playing.game.synchronize(full);
        }
    }

    pub fn snowman_outcome(&self) -> SnowmanOutcome {
        self.results.as_ref().map_or(SnowmanOutcome::Pending, |results| results.snowman)
    }

    fn running_match(&mut self) -> Option<&mut Match> {
        self.playing.as_deref_mut().filter(|_| self.phase == Phase::StageRunning)
    }

    pub fn click_tile(&mut self, tile: TilePosition, modifiers: Modifiers, bus: &mut Bus<Client>) {
        if let Some(playing) = self.running_match() {
            playing.click_tile(tile, modifiers, bus);
        }
    }

    pub fn click_human(&mut self, id: i32, modifiers: Modifiers, bus: &mut Bus<Client>) {
        if let Some(playing) = self.running_match() {
            playing.click_human(id, modifiers, bus);
        }
    }

    pub fn press_snowball_button(&mut self, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.button.is_held = true;
        }
        if let Some(playing) = self.running_match() {
            playing.make_snowball(bus);
        }
    }

    pub fn release_snowball_button(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.button.is_held = false;
        }
    }

    pub fn say(&self, message: String, bus: &mut Bus<Client>) {
        post(bus, &GameChat(message));
    }

    pub(super) fn receive_chat(&self, chat: GameChatFromPlayer, bus: &mut Bus<Client>) {
        self.show_chat(chat.user_id, chat.message, ArenaChatKind::Message, bus);
    }

    pub fn show_chat(&self, user_id: i32, message: String, kind: ArenaChatKind, bus: &mut Bus<Client>) {
        let Some(player) = self.players.iter().find(|player| player.user_id == user_id) else { return };
        let is_first_team = player.team == FIRST_TEAM;
        let chat = ArenaChat {
            user_id,
            message,
            name: player.name.clone(),
            figure: player.figure.clone(),
            gender: player.gender.clone(),
            team: player.team,
            offset_x: if is_first_team { -CHAT_OFFSET } else { CHAT_OFFSET },
            color: if is_first_team { FIRST_TEAM_CHAT_COLOR } else { SECOND_TEAM_CHAT_COLOR },
            kind,
        };
        emit(bus, SnowWarEvent::Chat(Box::new(chat)));
    }

    pub fn open_scores(&mut self, own_user: i32, sizes: Sizes, bus: &mut Bus<Client>) {
        let scores = self.scores.get_or_insert_with(|| Box::new(Scores::new(own_user, sizes)));
        scores.show(Board::Friends, bus);
        emit(bus, SnowWarEvent::ScoresOpened);
    }
}

fn settle_results(results: &mut Results, waits_for_rematch: bool) {
    if waits_for_rematch { results.wait_for_players() } else { results.finish() }
}
