use proto::messages::games::{GameDirectoryStatus, GameMode, GameTokenOffer};

use super::countdown::Countdown;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenPack {
    Small,
    Medium,
    Large,
}

impl TokenPack {
    pub fn localization_id(self) -> &'static str {
        match self {
            Self::Small => "GET_SNOWWAR_TOKENS",
            Self::Medium => "GET_SNOWWAR_TOKENS2",
            Self::Large => "GET_SNOWWAR_TOKENS3",
        }
    }

    pub fn of(localization_id: &str) -> Option<Self> {
        [Self::Small, Self::Medium, Self::Large].into_iter().find(|pack| pack.localization_id() == localization_id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Directory {
    pub selected_mode: GameMode,
    pub free_games_left: i32,
    pub has_unlimited_games: bool,
    pub games_played: Option<i32>,
    pub token_offers: Vec<GameTokenOffer>,
    death_match_enabled: bool,
    cooperative_enabled: bool,
    pub(super) block: Option<Countdown>,
}

impl Directory {
    pub fn is_enabled(&self, mode: GameMode) -> bool {
        match mode {
            GameMode::Teams => true,
            GameMode::DeathMatch => self.death_match_enabled,
            GameMode::Cooperative => self.cooperative_enabled,
        }
    }

    pub fn blocked_seconds(&self) -> i32 {
        self.block.map_or(0, |block| block.seconds_left())
    }

    pub fn has_games_left(&self) -> bool {
        self.free_games_left != 0
    }

    pub fn token_offer(&self, pack: TokenPack) -> Option<&GameTokenOffer> {
        self.token_offers.iter().rfind(|offer| offer.localization_id == pack.localization_id())
    }

    pub(super) fn update_modes(&mut self, status: &GameDirectoryStatus) {
        self.death_match_enabled = status.is_available() && status.death_match_enabled;
        self.cooperative_enabled = status.is_available() && status.cooperative_enabled;
    }

    pub(super) fn block_for(&mut self, seconds: i32, now: f64) {
        if seconds > 0 {
            self.block = Some(Countdown::new(seconds, now));
        }
    }

    pub(super) fn tick(&mut self, now: f64) -> bool {
        let changed = self.block.as_mut().is_some_and(|block| block.tick(now));
        self.block = self.block.filter(Countdown::is_running);
        changed
    }
}
