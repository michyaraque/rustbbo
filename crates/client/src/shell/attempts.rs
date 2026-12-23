use std::path::{Path, PathBuf};

use platform::storage;
use render::Hardware;

use super::stages::{Accepts, Stage};

const FILE: &str = "graphics";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const REMEMBERED_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const REPEATED: u32 = 2;
const SETTLED_PICTURES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    subject: String,
    times: u32,
    at_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Record {
    worked: Option<(String, i64)>,
    trying: Option<(String, String)>,
    failures: Vec<Failure>,
}

fn fields<const N: usize>(value: &str) -> Option<[&str; N]> {
    value.split('\t').collect::<Vec<_>>().try_into().ok()
}

impl Record {
    fn decode(text: &str) -> Self {
        let mut record = Self::default();
        let lines = || text.lines().filter_map(|line| line.split_once('='));
        if !lines().any(|line| line == ("version", VERSION)) {
            return record;
        }
        for (key, value) in lines() {
            match key {
                "worked" => record.worked = fields(value).and_then(|[backend, at]| Some((backend.to_string(), at.parse().ok()?))),
                "trying" => record.trying = fields(value).map(|[stage, adapter]| (stage.to_string(), adapter.to_string())),
                "failed" => record.failures.extend(fields(value).and_then(|[subject, times, at]| {
                    Some(Failure { subject: subject.to_string(), times: times.parse().ok()?, at_ms: at.parse().ok()? })
                })),
                _ => {}
            }
        }
        record
    }

    fn encode(&self) -> String {
        let mut lines = vec![format!("version={VERSION}")];
        lines.extend(self.worked.iter().map(|(backend, at)| format!("worked={backend}\t{at}")));
        lines.extend(self.trying.iter().map(|(stage, adapter)| format!("trying={stage}\t{adapter}")));
        lines.extend(self.failures.iter().map(|f| format!("failed={}\t{}\t{}", f.subject, f.times, f.at_ms)));
        lines.join("\n") + "\n"
    }
}

fn is_recent(at_ms: i64, now_ms: i64) -> bool {
    (0..REMEMBERED_MS).contains(&(now_ms - at_ms))
}

pub fn identity(info: &wgpu::AdapterInfo) -> String {
    let text = format!("{:?}|{}|{}|{}", info.backend, info.name, info.driver, info.driver_info);
    text.replace(['\t', '\n', '\r'], " ")
}

#[derive(Debug, Default)]
pub struct Attempts {
    dir: Option<PathBuf>,
    record: Record,
    broken: Option<(String, String)>,
    learns: bool,
    pictures: u32,
    now_ms: i64,
}

impl Attempts {
    pub fn load(dir: Option<&Path>, now_ms: i64) -> Self {
        let dir = dir.filter(|_| !platform::RUNS_IN_A_PAGE);
        let mut record = storage::read(dir, FILE).map_or_else(Record::default, |text| Record::decode(&text));
        record.failures.retain(|failure| is_recent(failure.at_ms, now_ms));
        record.worked = record.worked.filter(|(_, at)| is_recent(*at, now_ms));
        let broken = record.trying.take();
        if let Some((stage, adapter)) = &broken {
            let subject = if adapter.is_empty() { stage } else { adapter };
            match record.failures.iter_mut().find(|failure| failure.subject == *subject) {
                Some(failure) => (failure.times, failure.at_ms) = (failure.times + 1, now_ms),
                None => record.failures.push(Failure { subject: subject.clone(), times: 1, at_ms: now_ms }),
            }
            record.worked = None;
        }
        Self { dir: dir.map(Path::to_path_buf), record, broken, learns: false, pictures: 0, now_ms }
    }

    pub fn trusting(dir: Option<&Path>, now_ms: i64) -> Self {
        let kept = Self::load(dir, now_ms);
        Self { record: Record::default(), broken: None, ..kept }
    }

    fn store(&self) {
        if let Err(e) = storage::write(self.dir.as_deref(), FILE, &self.record.encode()) {
            log::warn!("the graphics that work are not remembered: {e}");
        }
    }

    pub fn broke(&self, stage: &str) -> bool {
        self.broken.as_ref().is_some_and(|(broken, _)| broken == stage)
    }

    pub fn broken(&self) -> Option<&str> {
        self.broken.as_ref().map(|(stage, adapter)| if adapter.is_empty() { stage.as_str() } else { adapter.as_str() })
    }

    pub fn avoids(&self, subject: &str) -> bool {
        self.broken() == Some(subject) || self.record.failures.iter().any(|f| f.subject == subject && f.times >= REPEATED)
    }

    pub fn is_clean(&self) -> bool {
        self.broken.is_none() && !self.record.failures.iter().any(|f| f.times >= REPEATED)
    }

    pub fn worked(&self) -> Option<wgpu::Backend> {
        let (backend, _) = self.record.worked.as_ref()?;
        wgpu::Backend::ALL.into_iter().find(|known| format!("{known:?}") == *backend)
    }

    pub fn begin(&mut self, stage: &Stage, adapter: &str) {
        self.learns = stage.accepts == Accepts::Cards;
        self.record.trying = Some((stage.name.to_string(), adapter.to_string()));
        self.store();
    }

    pub fn end(&mut self) {
        if self.record.trying.take().is_some() {
            self.store();
        }
    }

    pub fn shown(&mut self, backend: wgpu::Backend, hardware: Hardware) {
        if self.record.trying.is_none() {
            return;
        }
        self.pictures += 1;
        if self.pictures < SETTLED_PICTURES {
            return;
        }
        if let Some((stage, adapter)) = self.record.trying.take() {
            self.record.failures.retain(|failure| failure.subject != stage && failure.subject != adapter);
        }
        let since = self.record.worked.take().filter(|(known, _)| *known == format!("{backend:?}")).map_or(self.now_ms, |(_, at)| at);
        self.record.worked = (self.learns && hardware == Hardware::Card).then(|| (format!("{backend:?}"), since));
        self.store();
    }
}

#[cfg(test)]
mod tests {
    use super::super::stages::{MODERN_ANYTHING, MODERN_CARDS, OPENGL_CARDS, stages};
    use super::*;
    use crate::engine::options::GraphicsApi;

    const CARD: &str = "Vulkan|Test card|driver|1.0";
    const START: i64 = 1_000_000_000_000;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("graphics-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn load(&self, days: i64) -> Attempts {
            Attempts::load(Some(&self.0), START + days * 24 * 60 * 60 * 1000)
        }

        fn crash(&self, days: i64) {
            self.load(days).begin(&MODERN_CARDS, CARD);
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn settle(attempts: &mut Attempts, backend: wgpu::Backend, hardware: Hardware) {
        for _ in 0..SETTLED_PICTURES {
            attempts.shown(backend, hardware);
        }
    }

    #[test]
    fn a_start_that_broke_is_skipped_once_and_a_second_one_for_a_week() {
        let folder = Folder::new("broken");
        assert!(!folder.load(0).avoids(CARD) && folder.load(0).is_clean());
        folder.crash(0);
        let mut next = folder.load(0);
        assert!(next.avoids(CARD) && next.broke("modern cards"));
        next.begin(&OPENGL_CARDS, "Gl|Test card||1.0");
        settle(&mut next, wgpu::Backend::Gl, Hardware::Card);
        assert!(!folder.load(0).avoids(CARD));
        folder.crash(1);
        let mut next = folder.load(1);
        next.begin(&OPENGL_CARDS, "");
        next.end();
        assert!(folder.load(2).avoids(CARD));
        assert!(!folder.load(9).avoids(CARD));
    }

    #[test]
    fn a_new_driver_is_another_subject() {
        let folder = Folder::new("driver");
        folder.crash(0);
        assert!(!folder.load(0).avoids("Vulkan|Test card|driver|1.1"));
    }

    #[test]
    fn a_card_that_worked_goes_first_for_a_week_and_the_processor_never() {
        let folder = Folder::new("worked");
        let mut attempts = folder.load(0);
        attempts.begin(&OPENGL_CARDS, "");
        attempts.shown(wgpu::Backend::Gl, Hardware::Card);
        assert_eq!(folder.load(0).worked(), None);
        settle(&mut attempts, wgpu::Backend::Gl, Hardware::Card);
        let mut again = folder.load(6);
        assert_eq!(again.worked(), Some(wgpu::Backend::Gl));
        again.begin(&OPENGL_CARDS, "");
        settle(&mut again, wgpu::Backend::Gl, Hardware::Card);
        assert_eq!(folder.load(8).worked(), None);
        let mut software = folder.load(8);
        software.begin(&MODERN_ANYTHING, "");
        settle(&mut software, wgpu::Backend::Vulkan, Hardware::Software);
        assert_eq!(folder.load(8).worked(), None);
        let mut chosen = folder.load(8);
        chosen.begin(&stages(GraphicsApi::OpenGl, None)[0], "");
        settle(&mut chosen, wgpu::Backend::Gl, Hardware::Card);
        assert_eq!(folder.load(8).worked(), None);
    }

    #[test]
    fn another_version_forgets_everything_and_a_trusting_start_ignores_it() {
        let folder = Folder::new("version");
        folder.crash(0);
        folder.crash(0);
        assert!(!Attempts::trusting(Some(&folder.0), START).avoids(CARD));
        let text = std::fs::read_to_string(folder.0.join(FILE)).unwrap().replace(VERSION, "0.0.0");
        assert_eq!(Record::decode(&text), Record::default());
        assert_eq!(Record::decode("nothing\nversion"), Record::default());
    }
}
