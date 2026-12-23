use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use platform::clock::Duration;
use platform::task;
use plugin_host::Engine;

use super::manager::handed::{self, Handed, Useless};
use super::manager::shelf::Trust;
use super::manager::shop::{Fetched, Problem};
use super::opened::{Opened, Unopened};
use super::store::{self, Saved, Watched};
use super::workbench::{self, Mistakes};

const LONGEST_GOODBYE: Duration = Duration::from_secs(5);

/// A plugin that is new in the folder, or has changed.
pub struct Arrival {
    pub path: PathBuf,
    pub plugin: Result<Opened, Unopened>,
    pub saved: Saved,
}

/// What the disk has told since the last time.
pub enum News {
    Gone(PathBuf),
    Arrived(Box<Arrival>),
    /// The folder has been looked at whole: how much each plugin has saved.
    Looked {
        sizes: BTreeMap<PathBuf, u64>,
        /// What does not build, by the folder of its plugin. Only for those who write plugins.
        mistakes: Mistakes,
    },
    Placed {
        fetched: Fetched,
        result: Result<(), Problem>,
    },
    /// A file the player dropped has been read.
    Handed(Result<Box<Handed>, Useless>),
    Deleted {
        path: PathBuf,
        result: io::Result<()>,
    },
}

enum Job {
    Look,
    Again(PathBuf),
    Write { path: PathBuf, bytes: Option<Vec<u8>> },
    Place { fetched: Fetched, path: PathBuf },
    Take { file: PathBuf, language: &'static str },
    Delete(PathBuf),
    Show,
    Finish(Sender<()>),
}

/// Where the files of the plugins are written, one after another and never in a frame.
#[derive(Clone, Default)]
pub struct Disk {
    jobs: Option<Sender<Job>>,
}

fn write(path: &Path, bytes: Option<&[u8]>) {
    let written = match bytes {
        Some(bytes) => path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| platform::files::replace(path, bytes)),
        None => std::fs::remove_file(path),
    };
    if let Err(e) = written {
        log::warn!("{} is not saved: {e}", path.display());
    }
}

impl Disk {
    fn give(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    /// Writes a file, or deletes it when there are no bytes. Without somebody to do it later, it is done at once.
    pub fn write(&self, path: PathBuf, bytes: Option<Vec<u8>>) {
        match &self.jobs {
            Some(_) => self.give(Job::Write { path, bytes }),
            None => write(&path, bytes.as_deref()),
        }
    }
}

struct Worker {
    engine: Engine,
    folder: PathBuf,
    trust: Trust,
    watched: Watched,
    news: Sender<News>,
}

impl Worker {
    fn tell(&self, news: News) {
        let _ = self.news.send(news);
    }

    fn look(&mut self) {
        for change in self.watched.changes(&self.folder) {
            self.tell(match change.package {
                Some(package) => {
                    let plugin = Opened::new(&self.engine, package, self.trust);
                    News::Arrived(Box::new(Arrival { saved: Saved::read(&change.path), plugin, path: change.path }))
                }
                None => News::Gone(change.path),
            });
        }
        let sizes = self.watched.paths().map(|path| (path.to_owned(), store::saved_size(path))).collect();
        let mistakes = if self.trust == Trust::Given { workbench::mistakes(&self.folder) } else { Mistakes::new() };
        self.tell(News::Looked { sizes, mistakes });
    }

    fn show(&self) {
        let folder = std::path::absolute(&self.folder).and_then(|folder| std::fs::create_dir_all(&folder).map(|()| folder));
        match folder {
            Ok(folder) => platform::browser::show_folder(&folder),
            Err(e) => log::warn!("the folder of the plugins cannot be opened: {e}"),
        }
    }

    fn work(mut self, jobs: &Receiver<Job>) {
        for job in jobs {
            match job {
                Job::Look => self.look(),
                Job::Again(path) => {
                    self.watched.forget(&path);
                    self.look();
                }
                Job::Write { path, bytes } => write(&path, bytes.as_deref()),
                Job::Place { fetched, path } => {
                    let result = fetched.place(&path);
                    self.tell(News::Placed { fetched, result });
                    self.look();
                }
                Job::Take { file, language } => {
                    self.look();
                    self.tell(News::Handed(handed::take(&file, &self.folder, language).map(Box::new)));
                }
                Job::Delete(path) => {
                    let result = store::delete(&path);
                    self.tell(News::Deleted { path, result });
                    self.look();
                }
                Job::Show => self.show(),
                Job::Finish(done) => {
                    let _ = done.send(());
                }
            }
        }
    }
}

/// The folder of the plugins, looked after away from the frame. What is asked of it is done in order.
#[derive(Default)]
pub struct Files {
    disk: Disk,
    news: Option<Receiver<News>>,
    is_looking: bool,
}

impl Files {
    pub fn open(folder: PathBuf, trust: Trust) -> Self {
        let (jobs, asked) = unbounded();
        let (told, news) = unbounded();
        let worker = Worker { engine: Engine::default(), folder, trust, watched: Watched::default(), news: told };
        task::spawn("plugin-files", async move || worker.work(&asked));
        Self { disk: Disk { jobs: Some(jobs) }, news: Some(news), is_looking: false }
    }

    pub fn disk(&self) -> &Disk {
        &self.disk
    }

    /// Looks for changes in the folder, unless it is already doing it.
    pub fn look(&mut self) {
        if !self.is_looking {
            self.is_looking = true;
            self.disk.give(Job::Look);
        }
    }

    /// Reads a plugin again as if it had just arrived.
    pub fn read_again(&self, path: PathBuf) {
        self.disk.give(Job::Again(path));
    }

    pub fn place(&self, fetched: Fetched, path: PathBuf) {
        self.disk.give(Job::Place { fetched, path });
    }

    /// Reads the file of a plugin that is not in the folder, after the folder itself: to know whether it takes the place of
    /// another one. What it says of itself is in this language.
    pub fn take(&self, file: PathBuf, language: &'static str) {
        self.disk.give(Job::Take { file, language });
    }

    pub fn delete(&self, path: PathBuf) {
        self.disk.give(Job::Delete(path));
    }

    /// Opens the folder in the file manager of the system.
    pub fn show(&self) {
        self.disk.give(Job::Show);
    }

    pub fn news(&mut self) -> Option<News> {
        let news = self.news.as_ref()?.try_recv().ok()?;
        if matches!(news, News::Looked { .. }) {
            self.is_looking = false;
        }
        Some(news)
    }

    /// Waits until everything is written, before the client closes.
    pub fn finish(&self) {
        let (done, finished) = bounded(1);
        self.disk.give(Job::Finish(done));
        if self.news.is_some() && finished.recv_timeout(LONGEST_GOODBYE).is_err() {
            log::warn!("the files of the plugins took too long to be written");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(files: &mut Files) -> Vec<String> {
        files.finish();
        std::iter::from_fn(|| files.news())
            .map(|news| match news {
                News::Gone(path) => format!("gone {}", path.file_name().unwrap_or_default().display()),
                News::Arrived(plugin) => {
                    let Arrival { path, saved, .. } = *plugin;
                    format!("arrived {} {}", path.file_name().unwrap_or_default().display(), saved.settings.unwrap_or_default())
                }
                News::Looked { sizes, .. } => format!("looked {}", sizes.values().sum::<u64>()),
                News::Placed { .. } => "placed".into(),
                News::Handed(taken) => format!("handed {}", taken.is_ok()),
                News::Deleted { result, .. } => format!("deleted {}", result.is_ok()),
            })
            .collect()
    }

    #[test]
    fn what_is_asked_is_done_in_order_and_away_from_the_frame() {
        let folder = std::env::temp_dir().join(format!("plugin-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("night-light.plugin");
        std::fs::write(&path, "x").expect("a plugin");
        let mut files = Files::open(folder.clone(), Trust::Given);
        files.look();
        files.look();
        assert_eq!(all(&mut files), ["arrived night-light.plugin ", "looked 0"], "the second look was one too many");
        files.look();
        assert_eq!(all(&mut files), ["looked 0"], "nothing has changed");
        files.disk().write(store::settings(&path), Some(b"{}".to_vec()));
        files.read_again(path.clone());
        assert_eq!(all(&mut files), ["arrived night-light.plugin {}", "looked 2"], "with what was written just before");
        files.delete(path.clone());
        assert_eq!(all(&mut files), ["deleted true", "gone night-light.plugin", "looked 0"]);
        files.delete(path);
        assert_eq!(all(&mut files), ["deleted false", "looked 0"]);
        assert_eq!(folder.read_dir().expect("the folder").count(), 0);
        let _ = std::fs::remove_dir_all(folder);
    }
}
