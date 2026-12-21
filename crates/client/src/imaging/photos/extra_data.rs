use std::sync::mpsc::{Receiver, Sender, channel};

use assets::fetch::{Http, RequestError};
use serde::Deserialize;

use super::data::PhotoData;

const BATCH_INTERVAL_MS: f64 = 200.0;
const BATCH_SIZE: usize = 50;
const REJECTED: &str = "REJECTED";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Named(String),
    Rejected,
}

#[derive(Debug, Deserialize)]
struct BatchEntry {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

pub struct ThumbnailNames {
    queue: Vec<String>,
    next_batch_ms: f64,
    sender: Sender<(String, Resolved)>,
    resolved: Receiver<(String, Resolved)>,
}

impl Default for ThumbnailNames {
    fn default() -> Self {
        let (sender, resolved) = channel();
        Self { queue: Vec::new(), next_batch_ms: 0.0, sender, resolved }
    }
}

fn parse_batch(body: &str) -> Vec<(String, Resolved)> {
    let entries: Vec<BatchEntry> = serde_json::from_str(body).unwrap_or_default();
    let resolve = |entry: BatchEntry| {
        let rejected = entry.status.as_deref() == Some(REJECTED);
        Some((entry.id?, if rejected { Resolved::Rejected } else { Resolved::Named(entry.url.unwrap_or_default()) }))
    };
    entries.into_iter().filter_map(resolve).collect()
}

fn run(work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name("photo-data".into()).spawn(work) {
        log::warn!("photo data: {e}");
    }
}

impl ThumbnailNames {
    pub fn request(&mut self, id: &str) {
        if !self.queue.iter().any(|queued| queued == id) {
            self.queue.push(id.to_string());
        }
    }

    pub fn request_single(&self, http: &Http, service: &str, id: &str) {
        let (http, url, id, sender) = (http.clone(), format!("{service}{id}"), id.to_string(), self.sender.clone());
        run(move || {
            let named = http.read_text(&url).ok().and_then(|body| Some(PhotoData::parse(&body)?.image_name()?.to_string()));
            if let Some(name) = named {
                sender.send((id, Resolved::Named(name))).ok();
            }
        });
    }

    pub fn tick(&mut self, http: &Http, service: &str, now_ms: f64) {
        if self.queue.is_empty() || service.is_empty() || now_ms < self.next_batch_ms {
            return;
        }
        self.next_batch_ms = now_ms + BATCH_INTERVAL_MS;
        let ids: Vec<String> = self.queue.drain(..self.queue.len().min(BATCH_SIZE)).collect();
        let (http, url, sender) = (http.clone(), service.to_string(), self.sender.clone());
        run(move || {
            let answer = http.post_json(&url, &serde_json::json!(ids).to_string());
            for entry in answer.as_deref().map(parse_batch).unwrap_or_default() {
                sender.send(entry).ok();
            }
        });
    }

    pub fn poll(&self) -> impl Iterator<Item = (String, Resolved)> {
        self.resolved.try_iter()
    }
}

pub struct ExtraDataRequest(Receiver<Result<String, RequestError>>);

impl ExtraDataRequest {
    pub fn start(http: &Http, service: &str, id: &str) -> Self {
        let (sender, receiver) = channel();
        let (http, url) = (http.clone(), format!("{service}{id}"));
        run(move || {
            sender.send(http.read_text(&url)).ok();
        });
        Self(receiver)
    }

    pub fn poll(&self) -> Option<Result<String, RequestError>> {
        self.0.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_name_or_reject_every_photo() {
        let body = r#"[{"id":"a","url":"photos/a"},{"id":"b","status":"REJECTED"},{"url":"lost"}]"#;
        assert_eq!(parse_batch(body), [("a".into(), Resolved::Named("photos/a".into())), ("b".into(), Resolved::Rejected)]);
        assert!(parse_batch("nothing").is_empty());
    }

    #[test]
    fn waiting_photos_are_asked_once() {
        let mut names = ThumbnailNames::default();
        names.request("a");
        names.request("a");
        names.request("b");
        assert_eq!(names.queue, ["a", "b"]);
    }
}
