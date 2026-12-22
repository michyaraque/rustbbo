use framework::Bus;
use proto::messages::games::{ExitGame, GameEnding, LeaveGame, PlayAgain};

use super::super::event::SnowWarEvent;
use super::super::results::{Results, ResultsState};
use super::super::{emit, post};
use super::{LeaveNotice, Phase, SnowWar};
use crate::host::Client;

impl SnowWar {
    pub(super) fn rejoining_results(&mut self) -> Option<&mut Results> {
        self.results.as_deref_mut().filter(|_| self.phase == Phase::Rejoining)
    }

    pub(super) fn close_results(&mut self, bus: &mut Bus<Client>) {
        if self.results.take().is_some() {
            emit(bus, SnowWarEvent::ResultsClosed);
        }
    }

    pub(in crate::modules::game_snowwar) fn end_game(&mut self, ending: GameEnding, bus: &mut Bus<Client>) {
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

    pub(in crate::modules::game_snowwar) fn rejoin(&mut self, room_before_game: i32, bus: &mut Bus<Client>) {
        self.phase = if self.waits_for_rematch { Phase::Rejoining } else { Phase::GameOver };
        self.room_before_game = Some(room_before_game).filter(|room| *room > -1);
        if let Some(results) = &mut self.results {
            settle_results(results, self.waits_for_rematch);
            self.waits_for_rematch = false;
            emit(bus, SnowWarEvent::ResultsChanged);
        }
    }

    pub(in crate::modules::game_snowwar) fn player_rematches(&mut self, user_id: i32, bus: &mut Bus<Client>) {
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
}

pub(super) fn settle_results(results: &mut Results, waits_for_rematch: bool) {
    if waits_for_rematch { results.wait_for_players() } else { results.finish() }
}
