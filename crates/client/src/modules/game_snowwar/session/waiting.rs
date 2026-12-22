use framework::Bus;
use proto::messages::games::{ExitGame, GameLobby, LeaveGame, LobbyPlayer, StageStillLoading};

use super::super::countdown::Countdown;
use super::super::event::SnowWarEvent;
use super::super::lobby::{Loading, Lobby, add_player};
use super::super::{emit, post};
use super::front_view::MainWindow;
use super::rematch::settle_results;
use super::{GameCenter, LeaveNotice, Page, Phase, SnowWar};
use crate::host::Client;

impl SnowWar {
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

    pub(in crate::modules::game_snowwar) fn create_lobby(&mut self, lobby: GameLobby, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn user_joined(&mut self, player: LobbyPlayer, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn user_left(&mut self, user_id: i32, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn start_countdown(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        let now = bus.time;
        if let Some(results) = self.rejoining_results() {
            results.start_countdown(seconds, now);
            emit(bus, SnowWarEvent::ResultsChanged);
        } else if let Some(lobby) = &mut self.lobby {
            lobby.countdown = Some(Countdown::new(seconds, now));
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(in crate::modules::game_snowwar) fn stop_countdown(&mut self, bus: &mut Bus<Client>) {
        if let Some(results) = self.rejoining_results() {
            results.wait_for_players();
            self.waits_for_rematch = true;
            emit(bus, SnowWarEvent::ResultsChanged);
        } else if let Some(lobby) = &mut self.lobby {
            lobby.countdown = None;
            emit(bus, SnowWarEvent::LobbyChanged);
        }
    }

    pub(in crate::modules::game_snowwar) fn queue_at(&mut self, position: i32) {
        if let Some(lobby) = &mut self.lobby {
            lobby.queue_position = Some(position);
        }
    }

    pub(in crate::modules::game_snowwar) fn start_game(&mut self, lobby: GameLobby, bus: &mut Bus<Client>) {
        self.set_mode(lobby.mode);
        self.phase = Phase::GameStarting;
        self.waits_for_rematch = false;
        self.close_results(bus);
        self.loading = Some(Loading::new(&lobby));
        self.players = lobby.players;
        emit(bus, SnowWarEvent::LoadingOpened);
    }

    pub(in crate::modules::game_snowwar) fn update_loading(&mut self, status: &StageStillLoading, bus: &mut Bus<Client>) {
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

    pub(super) fn return_to_room(&self, bus: &mut Bus<Client>) -> bool {
        let Some(room_id) = self.room_before_game else { return false };
        bus.outbox.send("GetGuestRoom", |w| {
            w.int(room_id).int(0).int(1);
        });
        true
    }

    pub(super) fn close_loading(&mut self, bus: &mut Bus<Client>) {
        if self.loading.take().is_some() {
            emit(bus, SnowWarEvent::LoadingClosed);
        }
    }
}
