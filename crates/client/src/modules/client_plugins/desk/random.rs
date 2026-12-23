use std::hash::{BuildHasher, RandomState};

use plugins::api::RandomHost;

use super::Desk;

impl RandomHost for Desk<'_, '_> {
    fn bits(&mut self) -> u64 {
        RandomState::new().hash_one(self.ctx.time().to_bits())
    }
}
