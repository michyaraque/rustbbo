pub const CLOSED: &str = "a page cannot run programs";

pub fn read_ahead() {}

pub fn find(_: &str) -> Option<std::path::PathBuf> {
    None
}

pub async fn run(_: crate::exchange::Errand<'_>) -> Result<Vec<u8>, crate::exchange::RunError> {
    Err(crate::exchange::RunError::Broken(CLOSED.to_owned()))
}

pub enum Opened {}

impl Opened {
    pub fn say(&mut self, _: &str) -> Result<(), crate::exchange::RunError> {
        match *self {}
    }

    pub fn next(&mut self, _: std::time::Duration) -> Result<Option<Vec<u8>>, crate::exchange::RunError> {
        match *self {}
    }
}

pub fn open(_: &crate::exchange::Launch<'_>, _: u64) -> Result<Opened, crate::exchange::RunError> {
    Err(crate::exchange::RunError::Broken(CLOSED.to_owned()))
}
