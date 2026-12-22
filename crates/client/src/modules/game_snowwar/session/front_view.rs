use framework::Bus;
use proto::messages::games::{
    AccountGameStatus, GameDirectoryStatus, GameMode, GetAccountGameStatus, LeaveGame, QuickJoinGame, SNOW_WAR_GAME_TYPE,
};

use super::super::directory::TokenPack;
use super::super::event::SnowWarEvent;
use super::super::{emit, post};
use super::{GameCenter, LeaveNotice, Page, SnowWar};
use crate::host::Client;

const MODE_WITHOUT_GAMES: &str = "gameFramework.onPlay.clicked.frontView";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainWindow {
    pub is_visible: bool,
    pub page: Page,
}

impl SnowWar {
    pub(in crate::modules::game_snowwar) fn receive_directory(&mut self, status: &GameDirectoryStatus, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn receive_account(&mut self, status: &AccountGameStatus, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn block_player(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        self.directory.block_for(seconds, bus.time);
        emit(bus, SnowWarEvent::DirectoryChanged);
    }

    pub(in crate::modules::game_snowwar) fn subscription_changed(&mut self, center: GameCenter, bus: &mut Bus<Client>) {
        self.request_account_status(bus);
        if !self.is_lobby_open() && center == GameCenter::Disabled {
            self.show_directory_if_open(bus);
        }
    }

    pub(super) fn request_account_status(&self, bus: &mut Bus<Client>) {
        post(bus, &GetAccountGameStatus { game_type: SNOW_WAR_GAME_TYPE });
    }

    pub(in crate::modules::game_snowwar) fn takes_promotion(&mut self) -> bool {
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

    pub(super) fn show_directory_if_open(&mut self, bus: &mut Bus<Client>) {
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

    pub(super) fn quick_join(&self, mode: GameMode, bus: &mut Bus<Client>) {
        if self.directory.is_enabled(mode) {
            post(bus, &QuickJoinGame(mode));
        }
    }

    pub(super) fn set_mode(&mut self, mode: GameMode) {
        self.mode = mode;
        if let Some(playing) = &mut self.playing {
            playing.game.set_mode(mode);
        }
    }
}
