use std::sync::Arc;

use ahash::AHashMap;
use assets::fetch::{Fetcher, Http};
use bytes::Bytes;
use serde::Deserialize;
use sound::decode::{Pcm, decode};

const WORKERS: usize = 2;

pub enum Fetched {
    Index(AHashMap<Box<str>, Box<str>>),
    Audio(Arc<Pcm>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Index,
    Generic(String),
    Furni(i32),
    Trax(i32),
}

impl Job {
    fn key(&self) -> String {
        match self {
            Self::Index => "index".into(),
            Self::Generic(name) => format!("generic:{name}"),
            Self::Furni(id) => format!("furni:{id}"),
            Self::Trax(id) => format!("trax:{id}"),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        if key == "index" {
            return Some(Self::Index);
        }
        let (kind, rest) = key.split_once(':')?;
        match kind {
            "generic" => Some(Self::Generic(rest.to_string())),
            "furni" => rest.parse().ok().map(Self::Furni),
            "trax" => rest.parse().ok().map(Self::Trax),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct Index {
    entries: Vec<Entry>,
}

fn decode_index(bytes: Bytes) -> Result<Fetched, String> {
    let index: Index = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(Fetched::Index(index.entries.into_iter().map(|e| (e.name.into_boxed_str(), e.file.into_boxed_str())).collect()))
}

fn decode_audio(bytes: Bytes) -> Result<Fetched, String> {
    decode(bytes.to_vec()).map(|pcm| Fetched::Audio(Arc::new(pcm)))
}

pub struct Loader {
    fetcher: Fetcher<Fetched>,
}

impl Loader {
    pub fn new(http: Http) -> Self {
        Self { fetcher: Fetcher::new(http, WORKERS) }
    }

    pub fn request(&mut self, job: &Job, url: &str) -> bool {
        let decode = if *job == Job::Index { decode_index } else { decode_audio };
        self.fetcher.request(&job.key(), url, decode)
    }

    pub fn poll(&mut self) -> Option<(Job, Result<Fetched, String>)> {
        loop {
            let done = self.fetcher.poll()?;
            if let Some(job) = Job::from_key(&done.key) {
                return Some((job, done.result.map_err(|e| e.to_string())));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_keys_round_trip() {
        for job in [Job::Index, Job::Generic("sound_respect_received".into()), Job::Furni(14), Job::Trax(-2)] {
            assert_eq!(Job::from_key(&job.key()), Some(job));
        }
    }
}
