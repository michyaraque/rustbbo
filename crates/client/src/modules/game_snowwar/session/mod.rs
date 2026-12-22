mod arena;
mod front_view;
mod rematch;
mod tokens;
mod waiting;

use super::directory::Directory;
use super::event::SnowWarEvent;
use super::lobby::{Loading, Lobby};
use super::playing::{Match, Pace};
use super::results::{Results, ResultsState};
use super::scores::{Board, Scores, Sizes};
use super::{emit, post};
use crate::host::{Client, Event};
use crate::modules::game_sound::{Cue, SoundRequest};
use framework::Bus;
use proto::messages::games::{CheckGameDirectoryStatus, GameMode, GetGameTokenOffers, LobbyPlayer};

pub use self::arena::ArenaField;
pub use self::front_view::MainWindow;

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
pub enum LeaveNotice {
    Send,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCenter {
    Enabled,
    Disabled,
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

    pub fn log(&self, action: &str, bus: &mut Bus<Client>) {
        let games = self.directory.free_games_left;
        bus.outbox.send("EventLog", |w| {
            w.str("GameFramework").str("SnowStorm").str(action).str("").int(games);
        });
    }

    pub(super) fn cancel_game(&mut self, bus: &mut Bus<Client>) {
        self.reset(bus);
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

    pub fn open_scores(&mut self, own_user: i32, sizes: Sizes, bus: &mut Bus<Client>) {
        let scores = self.scores.get_or_insert_with(|| Box::new(Scores::new(own_user, sizes)));
        scores.show(Board::Friends, bus);
        emit(bus, SnowWarEvent::ScoresOpened);
    }
}
