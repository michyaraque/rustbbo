use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::mpsc::{SendError, Sender, channel};
use std::time::{Duration, Instant};

const LONGEST_WAIT: Duration = Duration::from_secs(5);
const SLOW: Duration = Duration::from_millis(250);

static JOBS: LazyLock<Option<Sender<Job>>> = LazyLock::new(|| {
    let (jobs, asked) = channel::<Job>();
    let worker = std::thread::Builder::new().name("disk".into()).spawn(move || asked.into_iter().for_each(Job::work));
    worker.map_err(|e| log::warn!("files are written at once: {e}")).ok().map(|_| jobs)
});

#[derive(Debug)]
enum Job {
    Change { path: PathBuf, change: Change },
    Tell(Sender<()>),
}

#[derive(Debug)]
pub enum Change {
    Replace(String),
    Append { line: String, limit: u64 },
    DeleteOver(u64),
}

impl Change {
    fn make(self, path: &Path) -> io::Result<()> {
        match self {
            Self::Replace(text) => std::fs::write(path, text),
            Self::Append { line, limit } if !is_over(path, limit) => {
                writeln!(std::fs::OpenOptions::new().create(true).append(true).open(path)?, "{line}")
            }
            Self::DeleteOver(limit) if is_over(path, limit) => std::fs::remove_file(path),
            Self::Append { .. } | Self::DeleteOver(_) => Ok(()),
        }
    }
}

fn is_over(path: &Path, limit: u64) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() > limit)
}

impl Job {
    fn work(self) {
        let (path, change) = match self {
            Self::Change { path, change } => (path, change),
            Self::Tell(done) => return done.send(()).unwrap_or_default(),
        };
        let started = Instant::now();
        if let Err(e) = change.make(&path) {
            log::warn!("{} not saved: {e}", path.display());
        }
        if started.elapsed() >= SLOW {
            log::info!("the disk took {} ms to save {}", started.elapsed().as_millis(), path.display());
        }
    }
}

fn give(job: Job) {
    let refused = match JOBS.as_ref() {
        Some(jobs) => jobs.send(job).err().map(|SendError(job)| job),
        None => Some(job),
    };
    if let Some(job) = refused {
        job.work();
    }
}

pub fn later(path: PathBuf, change: Change) {
    give(Job::Change { path, change });
}

pub fn settle() {
    let (done, told) = channel();
    give(Job::Tell(done));
    if told.recv_timeout(LONGEST_WAIT).is_err() {
        log::warn!("the disk is too slow, what was being saved is left behind");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_change_in_the_order_they_were_asked_to() {
        let folder = std::env::temp_dir().join(format!("disk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a temporary folder");
        let path = folder.join("notes");
        let read = || std::fs::read_to_string(&path).ok();
        later(path.clone(), Change::Replace("one\n".into()));
        later(path.clone(), Change::Append { line: "two".into(), limit: 100 });
        later(path.clone(), Change::Append { line: "too long already".into(), limit: 4 });
        later(path.clone(), Change::DeleteOver(8));
        settle();
        assert_eq!(read().as_deref(), Some("one\ntwo\n"));
        later(path.clone(), Change::DeleteOver(4));
        settle();
        assert_eq!(read(), None);
        let _ = std::fs::remove_dir_all(folder);
    }
}
