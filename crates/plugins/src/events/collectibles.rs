use serde::{Deserialize, Serialize};

use crate::collectibles::{Collection, CollectorScore};

/// Your collections, as an answer to `Collectibles.ask()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collections {
    /// Each one of them, also those where you have nothing yet.
    pub collections: Vec<Collection>,
    /// Your points and your level.
    pub score: CollectorScore,
}
