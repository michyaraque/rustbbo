use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Journal;

impl Journal {
    pub fn open(_dir: Option<&Path>, _file: &str) -> Self {
        Self
    }

    pub fn note(&self, line: &str) {
        log::warn!("{line}");
    }
}

#[derive(Debug)]
pub struct Watchdog;

impl Watchdog {
    pub fn start(_journal: Journal, _stages: &'static [&'static str], _patience: Duration) -> Self {
        Self
    }

    pub fn enter(&self, _stage: u8) {}
}
