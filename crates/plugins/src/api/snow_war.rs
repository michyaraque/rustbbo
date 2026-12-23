use serde::{Deserialize, Serialize};

choices! {
    /// The part of a SnowWar match.
    SnowWarStage {
        /// The players are gathering.
        Gathering,
        /// The arena is loading.
        Loading,
        /// The countdown before it starts.
        Countdown,
        /// The snowballs are flying.
        Playing,
        /// The time is over.
        Ending,
        /// The results are shown.
        Over,
    }
}

/// How a SnowWar match goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnowWarMatch {
    /// The part of the match.
    pub stage: SnowWarStage,
    /// Whether you are in the arena.
    pub in_arena: bool,
}

/// The SnowWar game.
#[plugin_macros::calls(SnowWar)]
pub trait SnowWarHost {
    /// How the match goes, when there is one.
    fn current(&mut self) -> Option<SnowWarMatch>;

    /// Opens the window of the game, to look for a match.
    fn open(&mut self);

    /// Leaves the arena and goes back to the room.
    fn leave(&mut self);
}
