use crate::exchange::Failure;

pub fn failed(failure: Failure, reason: &str) {
    log::error!("{failure:?}: {reason}");
}
