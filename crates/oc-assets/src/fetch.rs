use std::sync::Arc;
use std::time::Duration;

use ahash::AHashSet;
use bytes::Bytes;
use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::cache::DiskCache;

const MAX_BODY: u64 = 64 << 20;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0 Safari/537.36";

#[derive(Debug, Clone, thiserror::Error)]
#[error("{url}: {reason}")]
pub struct FetchError {
    pub url: String,
    pub reason: String,
}

pub fn absolute(url: &str) -> String {
    if url.starts_with("//") { format!("https:{url}") } else { url.to_string() }
}

#[derive(Clone)]
pub struct Http {
    agent: ureq::Agent,
    disk: Option<Arc<DiskCache>>,
}

impl Http {
    pub fn new(disk: Option<DiskCache>) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent(USER_AGENT)
            .build()
            .new_agent();
        Self { agent, disk: disk.map(Arc::new) }
    }

    pub fn get(&self, url: &str) -> Result<Bytes, FetchError> {
        let url = absolute(url);
        if let Some(hit) = self.disk.as_ref().and_then(|d| d.get(&url)) {
            return Ok(Bytes::from(hit));
        }
        let error = |reason: String| FetchError { url: url.clone(), reason };
        let mut response = self.agent.get(&url).call().map_err(|e| error(e.to_string()))?;
        let body = response.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(|e| error(e.to_string()))?;
        if let Some(d) = &self.disk {
            d.put(&url, &body);
        }
        Ok(Bytes::from(body))
    }

    pub fn get_text(&self, url: &str) -> Result<String, FetchError> {
        let bytes = self.get(url)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| FetchError { url: url.into(), reason: "not utf-8".into() })
    }
}

pub struct Done {
    pub url: String,
    pub result: Result<Bytes, FetchError>,
}

pub struct Fetcher {
    jobs: Sender<String>,
    done: Receiver<Done>,
    inflight: AHashSet<String>,
}

impl Fetcher {
    pub fn new(http: Http, workers: usize) -> Self {
        let (jobs, job_rx) = unbounded::<String>();
        let (done_tx, done) = unbounded();
        for i in 0..workers.max(1) {
            let (rx, tx, http) = (job_rx.clone(), done_tx.clone(), http.clone());
            std::thread::Builder::new()
                .name(format!("fetch-{i}"))
                .stack_size(256 << 10)
                .spawn(move || {
                    for url in rx {
                        let result = http.get(&url);
                        if tx.send(Done { url, result }).is_err() {
                            break;
                        }
                    }
                })
                .expect("spawn fetch worker");
        }
        Self { jobs, done, inflight: AHashSet::new() }
    }

    pub fn request(&mut self, url: &str) -> bool {
        if self.inflight.contains(url) {
            return false;
        }
        self.inflight.insert(url.to_string());
        self.jobs.send(url.to_string()).is_ok()
    }

    pub fn is_pending(&self, url: &str) -> bool {
        self.inflight.contains(url)
    }

    pub fn poll(&mut self) -> Option<Done> {
        let done = self.done.try_recv().ok()?;
        self.inflight.remove(&done.url);
        Some(done)
    }
}
