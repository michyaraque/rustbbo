use proto::messages::games::{GameLobby, GameMode, LobbyPlayer};

use super::countdown::Countdown;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyNotice {
    StartsIn(i32),
    QueuePosition(i32),
    WaitingForPlayers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArenaName {
    pub mode: GameMode,
    pub field_type: i32,
}

impl ArenaName {
    pub fn of(lobby: &GameLobby) -> Self {
        Self { mode: lobby.mode, field_type: lobby.field_type }
    }

    pub fn localized(self, text: impl Fn(&str) -> Option<String>) -> String {
        match self.mode {
            GameMode::Cooperative => text("snowwar.pve.mode").unwrap_or_else(|| "Snowman defence".to_owned()),
            GameMode::Teams | GameMode::DeathMatch => {
                let key = format!("snowwar.field.name.{}", self.field_type);
                text(&key).unwrap_or(key)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Lobby {
    pub arena: ArenaName,
    pub teams: i32,
    pub maximum_players: i32,
    pub players: Vec<LobbyPlayer>,
    pub(super) queue_position: Option<i32>,
    pub(super) countdown: Option<Countdown>,
}

impl Lobby {
    pub(super) fn new(lobby: &GameLobby) -> Self {
        Self {
            arena: ArenaName::of(lobby),
            teams: lobby.teams,
            maximum_players: lobby.maximum_players,
            players: Vec::new(),
            queue_position: None,
            countdown: None,
        }
    }

    pub fn notice(&self) -> LobbyNotice {
        match (self.countdown, self.queue_position) {
            (Some(countdown), _) => LobbyNotice::StartsIn(countdown.seconds_left()),
            (None, Some(position)) => LobbyNotice::QueuePosition(position),
            (None, None) => LobbyNotice::WaitingForPlayers,
        }
    }
}

pub(super) fn add_player(players: &mut Vec<LobbyPlayer>, player: LobbyPlayer) {
    if players.iter().all(|known| known.user_id != player.user_id) {
        players.push(player);
    }
}

#[derive(Debug, Clone)]
pub struct Loading {
    pub arena: ArenaName,
    pub players: Vec<LobbyPlayer>,
    pub pending_players: Vec<i32>,
}

impl Loading {
    pub(super) fn new(lobby: &GameLobby) -> Self {
        let mut players = lobby.players.clone();
        players.sort_by_key(|player| std::cmp::Reverse(player.skill_level));
        let pending_players = players.iter().map(|player| player.user_id).collect();
        Self { arena: ArenaName::of(lobby), players, pending_players }
    }

    pub fn is_everyone_ready(&self) -> bool {
        self.pending_players.is_empty()
    }
}
