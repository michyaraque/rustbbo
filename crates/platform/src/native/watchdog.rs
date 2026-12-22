use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::clock::unix_millis;

const FILE: &str = "stalls.log";
const LARGEST: u64 = 64 * 1024;
const CHECK_EVERY: Duration = Duration::from_millis(250);
const STAGE_BITS: u32 = 8;
const NOT_STARTED: u64 = 0;

#[derive(Debug, Clone, Default)]
pub struct Journal(Option<PathBuf>);

impl Journal {
    pub fn open(dir: Option<&Path>) -> Self {
        let path = dir.map(|dir| dir.join(FILE));
        if let Some(path) = path.as_ref().filter(|path| is_full(path)) {
            let _ = std::fs::remove_file(path);
        }
        Self(path)
    }

    pub fn note(&self, line: &str) {
        log::warn!("{line}");
        let Some(path) = self.0.as_ref().filter(|path| !is_full(path)) else { return };
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{} {line}", unix_millis());
        }
    }
}

fn is_full(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() > LARGEST)
}

#[derive(Debug)]
pub struct Watchdog {
    beat: Arc<AtomicU64>,
    started: Instant,
}

impl Watchdog {
    pub fn start(journal: Journal, stages: &'static [&'static str], patience: Duration) -> Self {
        let (beat, started) = (Arc::new(AtomicU64::new(NOT_STARTED)), Instant::now());
        let watched = beat.clone();
        let spawned = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
            let mut stall = Stall::default();
            while Arc::strong_count(&watched) > 1 {
                std::thread::sleep(CHECK_EVERY.min(patience));
                if let Some(line) = stall.follow(watched.load(Ordering::Relaxed), millis(started), stages, patience) {
                    journal.note(&line);
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("watchdog: {e}");
        }
        Self { beat, started }
    }

    pub fn enter(&self, stage: u8) {
        self.beat.store(millis(self.started) << STAGE_BITS | u64::from(stage), Ordering::Relaxed);
    }
}

fn millis(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

#[derive(Debug, Default)]
struct Stall {
    told: Option<u64>,
}

impl Stall {
    fn follow(&mut self, beat: u64, now: u64, stages: &[&str], patience: Duration) -> Option<String> {
        let name = |beat: u64| stages.get((beat & 0xFF) as usize).copied().unwrap_or("unknown");
        let since = |beat: u64| beat >> STAGE_BITS;
        match self.told {
            _ if beat == NOT_STARTED => None,
            Some(told) if told == beat => None,
            Some(told) => {
                self.told = None;
                Some(format!("went on after {} ms in: {}", since(beat).saturating_sub(since(told)), name(told)))
            }
            None if u128::from(now.saturating_sub(since(beat))) >= patience.as_millis() => {
                self.told = Some(beat);
                Some(format!("stopped in: {}", name(beat)))
            }
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGES: [&str; 2] = ["idle", "draw"];

    #[test]
    fn a_stall_is_told_once_and_again_when_it_ends() {
        let patience = Duration::from_millis(1000);
        let mut stall = Stall::default();
        let at = |ms: u64, stage: u64| ms << STAGE_BITS | stage;
        let mut follow = |beat, now| stall.follow(beat, now, &STAGES, patience);
        assert_eq!(follow(NOT_STARTED, 9000), None);
        assert_eq!(follow(at(100, 1), 900), None);
        assert_eq!(follow(at(100, 1), 1100).as_deref(), Some("stopped in: draw"));
        assert_eq!(follow(at(100, 1), 5000), None);
        assert_eq!(follow(at(5100, 0), 5200).as_deref(), Some("went on after 5000 ms in: draw"));
        assert_eq!(follow(at(5100, 0), 5300), None);
    }

    #[test]
    fn a_blocked_thread_leaves_a_line_in_the_journal() {
        let dir = std::env::temp_dir().join(format!("watchdog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let watchdog = Watchdog::start(Journal::open(Some(&dir)), &STAGES, Duration::from_millis(20));
        watchdog.enter(1);
        let told = (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            std::fs::read_to_string(dir.join(FILE)).is_ok_and(|text| text.contains("stopped in: draw"))
        });
        drop(watchdog);
        let _ = std::fs::remove_dir_all(dir);
        assert!(told, "the journal has no line about the stall");
    }
}
