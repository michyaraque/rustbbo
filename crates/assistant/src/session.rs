use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use platform::program::Opened;

pub struct EmptyFolder(pub PathBuf);

impl EmptyFolder {
    pub fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("assistant-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for EmptyFolder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            log::debug!("the folder {} stays: {error}", self.0.display());
        }
    }
}

pub struct Running {
    pub program: Opened,
    pub folder: EmptyFolder,
    pub model: String,
    pub told: usize,
}

#[derive(Default)]
struct Shared {
    is_over: AtomicBool,
    running: Mutex<Option<Running>>,
}

#[derive(Clone, Default)]
pub struct Session(Arc<Shared>);

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session").field("is_over", &self.is_over()).finish_non_exhaustive()
    }
}

impl Session {
    pub fn is_over(&self) -> bool {
        self.0.is_over.load(Ordering::Acquire)
    }

    pub fn close(&self) {
        self.0.is_over.store(true, Ordering::Release);
        if let Ok(mut running) = self.0.running.try_lock() {
            running.take();
        }
    }

    pub fn with<T>(&self, use_it: impl FnOnce(&mut Option<Running>) -> T) -> T {
        let mut running = self.0.running.lock().expect("nobody failed while holding the program");
        let used = use_it(&mut running);
        if self.is_over() {
            running.take();
        }
        used
    }
}
