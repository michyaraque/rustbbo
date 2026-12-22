use std::sync::{Arc, RwLock};
use std::time::Duration;

use ahash::{AHashMap, AHashSet};
use bytes::Bytes;
use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::cache::DiskCache;
use crate::hab::HabArchive;

const RETRIES: usize = 2;
const MAX_BODY: u64 = 64 << 20;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0 Safari/537.36";

#[derive(Debug, Clone, thiserror::Error)]
#[error("{url}: {reason}")]
pub struct FetchError {
    pub url: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    #[error("http status {0}")]
    Status(u16),
    #[error("{0}")]
    Transport(String),
}

impl From<ureq::Error> for RequestError {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(status) => Self::Status(status),
            other => Self::Transport(other.to_string()),
        }
    }
}

pub fn absolute(url: &str) -> String {
    if url.starts_with("//") { format!("https:{url}") } else { url.to_string() }
}

type Mounts = AHashMap<String, (Arc<HabArchive>, usize)>;

#[derive(Clone)]
pub struct Http {
    agent: ureq::Agent,
    disk: Option<Arc<DiskCache>>,
    mounts: Arc<RwLock<Mounts>>,
}

impl Http {
    pub fn new(disk: Option<DiskCache>) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).user_agent(USER_AGENT).build().new_agent();
        Self { agent, disk: disk.map(Arc::new), mounts: Arc::default() }
    }

    pub fn mount(&self, prefix: &str, archive: Arc<HabArchive>) {
        let mut mounts = self.mounts.write().unwrap_or_else(|e| e.into_inner());
        for (index, entry) in archive.entries.iter().enumerate() {
            mounts.insert(format!("{prefix}/{}", entry.name), (archive.clone(), index));
        }
    }

    fn mounted(&self, url: &str) -> Option<Result<Bytes, FetchError>> {
        let mounts = self.mounts.read().unwrap_or_else(|e| e.into_inner());
        let (archive, index) = mounts.get(url)?;
        Some(archive.read(&archive.entries[*index]).map_err(|e| FetchError { url: url.into(), reason: e.to_string() }))
    }

    pub fn get(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, true)
    }

    pub fn get_fresh(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, false)
    }

    fn fetch(&self, url: &str, cached: bool) -> Result<Bytes, FetchError> {
        let url = absolute(url);
        if let Some(entry) = self.mounted(&url) {
            return entry;
        }
        if let Some(path) = url.strip_prefix("file://") {
            return std::fs::read(path).map(Bytes::from).map_err(|e| FetchError { url: url.clone(), reason: e.to_string() });
        }
        let disk = self.disk.as_ref().filter(|_| cached);
        if let Some(hit) = disk.and_then(|d| d.get(&url)) {
            return Ok(Bytes::from(hit));
        }
        let error = |reason: String| FetchError { url: url.clone(), reason };
        let mut response = self.agent.get(&url).call().map_err(|e| error(e.to_string()))?;
        let body = response.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(|e| error(e.to_string()))?;
        if let Some(d) = disk {
            d.put(&url, &body);
        }
        Ok(Bytes::from(body))
    }

    pub fn read_text(&self, url: &str) -> Result<String, RequestError> {
        Ok(self.agent.get(absolute(url)).call()?.body_mut().with_config().limit(MAX_BODY).read_to_string()?)
    }

    pub fn post_json(&self, url: &str, body: &str) -> Result<String, RequestError> {
        let request = self.agent.post(absolute(url)).header("Content-Type", "application/json");
        Ok(request.send(body)?.body_mut().with_config().limit(MAX_BODY).read_to_string()?)
    }

    pub fn get_text(&self, url: &str) -> Result<String, FetchError> {
        let bytes = self.get(url)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| FetchError { url: url.into(), reason: "not utf-8".into() })
    }
}

fn attempt<T, E>(retries: usize, mut request: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    let mut result = request();
    for _ in 0..retries {
        if result.is_ok() {
            break;
        }
        result = request();
    }
    result
}

pub struct Done<T> {
    pub key: String,
    pub result: Result<T, FetchError>,
}

pub type Decode<T> = fn(Bytes) -> Result<T, String>;

struct Job<T> {
    key: String,
    url: String,
    decode: Decode<T>,
}

pub struct Fetcher<T> {
    jobs: Sender<Job<T>>,
    done: Receiver<Done<T>>,
    inflight: AHashSet<String>,
}

impl<T: Send + 'static> Fetcher<T> {
    pub fn new(http: Http, workers: usize) -> Self {
        let (jobs, job_rx) = unbounded::<Job<T>>();
        let (done_tx, done) = unbounded();
        for i in 0..workers.max(1) {
            let (rx, tx, http) = (job_rx.clone(), done_tx.clone(), http.clone());
            std::thread::Builder::new()
                .name(format!("fetch-{i}"))
                .spawn(move || {
                    for Job { key, url, decode } in rx {
                        let fetched = attempt(RETRIES, || http.get(&url));
                        let result = fetched.and_then(|bytes| decode(bytes).map_err(|reason| FetchError { url: url.clone(), reason }));
                        if tx.send(Done { key, result }).is_err() {
                            break;
                        }
                    }
                })
                .expect("spawn fetch worker");
        }
        Self { jobs, done, inflight: AHashSet::new() }
    }

    pub fn request(&mut self, key: &str, url: &str, decode: Decode<T>) -> bool {
        if !self.inflight.insert(key.to_string()) {
            return false;
        }
        self.jobs.send(Job { key: key.to_string(), url: url.to_string(), decode }).is_ok()
    }

    pub fn is_pending(&self, key: &str) -> bool {
        self.inflight.contains(key)
    }

    pub fn poll(&mut self) -> Option<Done<T>> {
        let done = self.done.try_recv().ok()?;
        self.inflight.remove(&done.key);
        Some(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_request_is_repeated_twice() {
        let mut calls = 0;
        let mut request = |fails: usize| {
            calls = 0;
            let result = attempt(RETRIES, || {
                calls += 1;
                if calls > fails { Ok(calls) } else { Err("timeout") }
            });
            (result, calls)
        };
        assert_eq!(request(0), (Ok(1), 1));
        assert_eq!(request(2), (Ok(3), 3));
        assert_eq!(request(5), (Err("timeout"), 3));
    }
}
