use proto::messages::games::{GameEnding, GameHighlights, GameLobby, GameResult, LobbyPlayer, SnowmanOutcome, TeamPlayer};

use super::countdown::Countdown;
use super::lobby::{ArenaName, add_player};

const RESULT_COLUMNS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultsState {
    Results,
    PendingRematch,
    Waiting,
    Lobby,
    AfterGame,
}

#[derive(Debug, Clone)]
pub struct ResultPlayer {
    pub player: TeamPlayer,
    pub team: i32,
    pub column: i32,
    pub will_rejoin: bool,
}

#[derive(Debug, Clone)]
pub struct Results {
    pub state: ResultsState,
    pub result: GameResult,
    pub highlights: GameHighlights,
    pub snowman: SnowmanOutcome,
    pub team_scores: Vec<(i32, i32)>,
    pub players: Vec<ResultPlayer>,
    pub lobby_players: Vec<LobbyPlayer>,
    pub next_arena: Option<ArenaName>,
    pub(super) countdown: Option<Countdown>,
}

impl Results {
    pub(super) fn new(ending: GameEnding, now: f64) -> Self {
        let team_scores = ending.teams.iter().map(|team| (team.team, team.score)).collect();
        let is_death_match = ending.result.death_match;
        let players = ending.teams.into_iter().flat_map(|team| {
            let first_column = team.players.len().div_ceil(RESULT_COLUMNS);
            team.players.into_iter().enumerate().map(move |(index, player)| ResultPlayer {
                player,
                team: team.team,
                column: if !is_death_match { team.team } else { 1 + i32::from(index >= first_column) },
                will_rejoin: false,
            })
        });
        Self {
            state: ResultsState::Results,
            result: ending.result,
            highlights: ending.highlights,
            snowman: ending.snowman,
            team_scores,
            players: players.collect(),
            lobby_players: Vec::new(),
            next_arena: None,
            countdown: Some(Countdown::new(ending.seconds_to_next_state, now)),
        }
    }

    pub fn seconds_left(&self) -> i32 {
        self.countdown.map_or(0, |countdown| countdown.seconds_left())
    }

    pub(super) fn rematches(&mut self, user_id: i32) {
        self.players.iter_mut().filter(|entry| entry.player.user_id == user_id).for_each(|entry| entry.will_rejoin = true);
    }

    pub(super) fn wait_for_players(&mut self) {
        self.state = ResultsState::Waiting;
        self.countdown = None;
        self.players.retain(|entry| entry.will_rejoin);
    }

    pub(super) fn finish(&mut self) {
        self.state = ResultsState::AfterGame;
    }

    pub(super) fn open_lobby(&mut self, lobby: &GameLobby) {
        self.state = ResultsState::Lobby;
        self.players.clear();
        self.next_arena = Some(ArenaName::of(lobby));
        self.lobby_players.clear();
        lobby.players.iter().for_each(|player| self.join(player.clone()));
    }

    pub(super) fn join(&mut self, player: LobbyPlayer) {
        add_player(&mut self.lobby_players, player);
    }

    pub(super) fn leave(&mut self, user_id: i32) {
        self.lobby_players.retain(|player| player.user_id != user_id);
    }

    pub(super) fn start_countdown(&mut self, seconds: i32, now: f64) {
        self.state = ResultsState::Lobby;
        self.countdown = Some(Countdown::new(seconds, now));
    }
}
