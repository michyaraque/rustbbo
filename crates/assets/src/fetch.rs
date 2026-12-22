use std::sync::{Arc, RwLock};

use ahash::{AHashMap, AHashSet};
use bytes::Bytes;
use crossbeam_channel::{Receiver, unbounded};
use platform::http::Client;
pub use platform::http::RequestError;
use platform::task::{self, Portable};

use crate::cache::{ResponseCache, keep_for};
use crate::hab::HabArchive;

const RETRIES: usize = 2;

#[derive(Debug, Clone, thiserror::Error)]
#[error("{url}: {reason}")]
pub struct FetchError {
    pub url: String,
    pub reason: String,
    passing: bool,
}

impl FetchError {
    pub fn lasting(url: impl Into<String>, reason: impl ToString) -> Self {
        Self { url: url.into(), reason: reason.to_string(), passing: false }
    }

    fn request(url: &str, error: &RequestError) -> Self {
        Self { url: url.into(), reason: error.to_string(), passing: error.is_passing() }
    }
}

pub fn absolute(url: &str) -> String {
    if url.starts_with("//") { format!("https:{url}") } else { url.to_string() }
}

fn text(body: Vec<u8>) -> Result<String, RequestError> {
    String::from_utf8(body).map_err(|_| RequestError::Transport("not utf-8".into()))
}

type Mounts = AHashMap<String, (Arc<HabArchive>, usize)>;

#[derive(Clone)]
pub struct Http {
    client: Client,
    kept: Option<ResponseCache>,
    mounts: Arc<RwLock<Mounts>>,
}

impl Http {
    pub fn new(kept: Option<ResponseCache>) -> Self {
        Self { client: Client::new(), kept, mounts: Arc::default() }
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
        Some(archive.read(&archive.entries[*index]).map_err(|e| FetchError::lasting(url, e)))
    }

    pub async fn get(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, Freshness::Kept).await
    }

    pub async fn get_fresh(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, Freshness::Live).await
    }

    async fn fetch(&self, url: &str, freshness: Freshness) -> Result<Bytes, FetchError> {
        let url = absolute(url);
        if let Some(entry) = self.mounted(&url) {
            return entry;
        }
        if let Some(path) = url.strip_prefix("file://") {
            return platform::files::read(path).map(Bytes::from).map_err(|e| FetchError::lasting(&url, e));
        }
        let kept = match freshness {
            Freshness::Kept => self.kept.as_ref().zip(keep_for(&url)),
            Freshness::Live => None,
        };
        if let Some((cache, keep)) = kept
            && let Some(hit) = cache.get(&url, keep).await
        {
            return Ok(Bytes::from(hit));
        }
        let body = self.client.get(&url).await.map_err(|e| FetchError::request(&url, &e))?;
        if let Some((cache, _)) = kept {
            cache.put(&url, &body).await;
        }
        Ok(Bytes::from(body))
    }

    pub async fn read_text(&self, url: &str) -> Result<String, RequestError> {
        text(self.client.get(&absolute(url)).await?)
    }

    pub async fn post_json(&self, url: &str, body: &str) -> Result<String, RequestError> {
        text(self.client.post_json(&absolute(url), body).await?)
    }

    pub async fn get_text(&self, url: &str) -> Result<String, FetchError> {
        let bytes = self.get(url).await?;
        String::from_utf8(bytes.to_vec()).map_err(|_| FetchError::lasting(url, "not utf-8"))
    }
}

async fn attempt<T>(retries: usize, mut request: impl AsyncFnMut() -> Result<T, FetchError>) -> Result<T, FetchError> {
    let mut result = request().await;
    for _ in 0..retries {
        if !result.as_ref().is_err_and(|error| error.passing) {
            break;
        }
        result = request().await;
    }
    result
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freshness {
    Kept,
    Live,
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
    jobs: async_channel::Sender<Job<T>>,
    done: Receiver<Done<T>>,
    inflight: AHashSet<String>,
}

impl<T: Portable + 'static> Fetcher<T> {
    pub fn new(http: Http, workers: usize) -> Self {
        let (jobs, waiting) = async_channel::unbounded::<Job<T>>();
        let (sender, done) = unbounded();
        for i in 0..workers.max(1) {
            let (waiting, sender, http) = (waiting.clone(), sender.clone(), http.clone());
            task::spawn(&format!("fetch-{i}"), async move || {
                while let Ok(Job { key, url, decode }) = waiting.recv().await {
                    let fetched = attempt(RETRIES, async || http.get(&url).await).await;
                    let result = fetched.and_then(|bytes| decode(bytes).map_err(|reason| FetchError::lasting(&url, reason)));
                    if sender.send(Done { key, result }).is_err() {
                        break;
                    }
                    task::breathe().await;
                }
            });
        }
        Self { jobs, done, inflight: AHashSet::new() }
    }

    pub fn request(&mut self, key: &str, url: &str, decode: Decode<T>) -> bool {
        if !self.inflight.insert(key.to_string()) {
            return false;
        }
        self.jobs.try_send(Job { key: key.to_string(), url: url.to_string(), decode }).is_ok()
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

    fn attempts(fails: usize, error: RequestError) -> (bool, usize) {
        let mut calls = 0;
        let result = task::block_on(attempt(RETRIES, async || {
            calls += 1;
            if calls > fails { Ok(()) } else { Err(FetchError::request("https://site.test/a", &error)) }
        }));
        (result.is_ok(), calls)
    }

    #[test]
    fn a_passing_failure_is_repeated_twice() {
        for error in [RequestError::Transport("timeout".into()), RequestError::Status(503)] {
            assert_eq!(attempts(0, error.clone()), (true, 1));
            assert_eq!(attempts(2, error.clone()), (true, 3));
            assert_eq!(attempts(5, error), (false, 3));
        }
    }

    #[test]
    fn a_missing_file_is_asked_for_once() {
        assert_eq!(attempts(5, RequestError::Status(404)), (false, 1));
        assert_eq!(attempts(5, RequestError::Status(403)), (false, 1));
    }
}
