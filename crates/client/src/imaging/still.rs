use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::Quad;

use crate::engine::assets::AssetStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Complete,
    Loading,
    Composing,
}

impl Outcome {
    pub fn when_loaded(loaded: bool) -> Self {
        if loaded { Self::Complete } else { Self::Loading }
    }

    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Composing, _) | (_, Self::Composing) => Self::Composing,
            (Self::Loading, _) | (_, Self::Loading) => Self::Loading,
            (Self::Complete, Self::Complete) => Self::Complete,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settled {
    epoch: u64,
    awaiting: Option<u64>,
}

impl Settled {
    pub fn after(outcome: Outcome, assets: &AssetStore) -> Option<Self> {
        let awaiting = match outcome {
            Outcome::Complete => None,
            Outcome::Loading => Some(assets.arrivals()),
            Outcome::Composing => return None,
        };
        Some(Self { epoch: assets.epoch(), awaiting })
    }

    pub fn holds(self, assets: &AssetStore) -> bool {
        self.epoch == assets.epoch() && self.awaiting.is_none_or(|arrivals| arrivals == assets.arrivals())
    }
}

#[derive(Debug, Default)]
pub struct StillImage {
    quads: Vec<Quad>,
    drawn: Option<(u64, Settled)>,
}

pub fn subject(parts: impl Hash) -> u64 {
    let mut hasher = AHasher::default();
    parts.hash(&mut hasher);
    hasher.finish()
}

impl StillImage {
    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn clear(&mut self) {
        self.quads.clear();
        self.drawn = None;
    }

    pub fn take(&mut self) -> Vec<Quad> {
        self.drawn = None;
        std::mem::take(&mut self.quads)
    }

    pub fn shows(&self, subject: u64, assets: &AssetStore) -> bool {
        self.drawn.is_some_and(|(drawn, settled)| drawn == subject && settled.holds(assets))
    }

    pub fn begin(&mut self) -> &mut Vec<Quad> {
        self.clear();
        &mut self.quads
    }

    pub fn finish(&mut self, subject: u64, outcome: Outcome, assets: &AssetStore) {
        self.drawn = Settled::after(outcome, assets).map(|settled| (subject, settled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Settings;

    #[test]
    fn a_picture_is_kept_until_its_subject_or_an_awaited_asset_changes() {
        let state = crate::engine::Engine::new(Settings::default(), |_| {}).state;
        let mut image = StillImage::default();
        let (chair, table) = (subject("chair"), subject("table"));
        assert!(!image.shows(chair, &state.assets));
        image.finish(chair, Outcome::Complete, &state.assets);
        assert!(image.shows(chair, &state.assets) && !image.shows(table, &state.assets));
        image.finish(chair, Outcome::Composing, &state.assets);
        assert!(!image.shows(chair, &state.assets));
        image.finish(chair, Outcome::Loading, &state.assets);
        assert!(image.shows(chair, &state.assets));
        image.clear();
        assert!(!image.shows(chair, &state.assets));
        assert_eq!(Outcome::Complete.and(Outcome::Loading), Outcome::Loading);
        assert_eq!(Outcome::Loading.and(Outcome::Composing), Outcome::Composing);
    }
}
