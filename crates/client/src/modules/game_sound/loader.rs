use std::sync::Arc;

use assets::fetch::{Fetcher, Http};
use bytes::Bytes;
use sound::decode::{Pcm, decode};

const WORKERS: usize = 2;

pub enum Fetched {
    Audio(Arc<Pcm>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Generic(String),
    Furni(i32),
    Trax(i32),
    Sample(i32),
}

impl Job {
    fn key(&self) -> String {
        match self {
            Self::Generic(name) => format!("generic:{name}"),
            Self::Furni(id) => format!("furni:{id}"),
            Self::Trax(id) => format!("trax:{id}"),
            Self::Sample(id) => format!("sample:{id}"),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        let (kind, rest) = key.split_once(':')?;
        match kind {
            "generic" => Some(Self::Generic(rest.to_string())),
            "furni" => rest.parse().ok().map(Self::Furni),
            "trax" => rest.parse().ok().map(Self::Trax),
            "sample" => rest.parse().ok().map(Self::Sample),
            _ => None,
        }
    }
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
        self.fetcher.request(&job.key(), url, decode_audio)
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
        for job in [Job::Generic("sound_respect_received".into()), Job::Furni(14), Job::Trax(-2), Job::Sample(737)] {
            assert_eq!(Job::from_key(&job.key()), Some(job));
        }
    }
}
