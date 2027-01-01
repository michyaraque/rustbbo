use std::path::{Path, PathBuf};
use std::time::Duration;

use zeroize::Zeroize;

use crate::clock::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    #[error("http status {0}")]
    Status(u16),
    #[error("{0}")]
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct VaultError(pub String);

#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    pub program: &'a Path,
    pub arguments: &'a [String],
    pub folder: &'a Path,
    pub without: &'a [&'a str],
}

#[derive(Debug, Clone, Copy)]
pub struct Errand<'a> {
    pub launch: Launch<'a>,
    pub input: &'a [u8],
    pub patience: Duration,
    pub largest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunError {
    #[error("it took too long")]
    TooSlow,
    #[error("{0}")]
    Broken(String),
}

const REQUEST_TIMEOUT: u16 = 408;
const TOO_EARLY: u16 = 425;
const TOO_MANY_REQUESTS: u16 = 429;
const SERVER_ERRORS: std::ops::RangeInclusive<u16> = 500..=599;

impl RequestError {
    pub fn is_passing(&self) -> bool {
        match self {
            Self::Status(status) => matches!(*status, REQUEST_TIMEOUT | TOO_EARLY | TOO_MANY_REQUESTS) || SERVER_ERRORS.contains(status),
            Self::Transport(_) => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Internet,
    ThisComputer,
}

pub struct Call {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Drop for Call {
    fn drop(&mut self) {
        self.url.zeroize();
        self.headers.iter_mut().for_each(|(_, value)| value.zeroize());
        self.body.zeroize();
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok(kind: &'static str, body: Vec<u8>) -> Self {
        Self { status: 200, kind, body }
    }

    pub fn refused(status: u16) -> Self {
        Self { status, kind: "text/plain", body: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Data(Vec<u8>),
    Nothing,
    Closed,
}

#[derive(Debug, Clone)]
pub struct Endpoint {
    pub url: String,
    pub subprotocol: String,
    pub origin: Option<String>,
}

#[derive(Debug)]
pub enum NetEvent {
    Opened,
    Data(Vec<u8>),
    Closed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Connection,
    Graphics,
    Loading,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Load {
    pub of_a_core: f32,
    pub of_the_machine: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub memory: u64,
    pub cpu: Option<Load>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Vitals {
    pub thread: Duration,
    pub process: Duration,
    pub page_faults: u32,
    pub resident: u64,
}

impl Vitals {
    pub fn since(self, before: Self, lasted: Duration) -> String {
        let share = |spent: Duration, was: Duration| spent.saturating_sub(was).as_secs_f64() / lasted.as_secs_f64().max(f64::EPSILON) * 100.0;
        format!(
            "main thread {:.1}% of a core, process {:.1}%, {} page faults, {} MiB in memory",
            share(self.thread, before.thread),
            share(self.process, before.process),
            self.page_faults.wrapping_sub(before.page_faults),
            self.resident >> 20,
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Urgency {
    #[default]
    Usual,
    Raised,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Speed {
    #[default]
    SystemDecides,
    Full,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Standing {
    pub urgency: Urgency,
    pub speed: Speed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkHandler<'a> {
    pub scheme: &'a str,
    pub argument: &'a str,
    pub name: &'a str,
}

#[cfg_attr(target_family = "wasm", expect(dead_code, reason = "a page has no faults of its own"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub code: u32,
    pub module: String,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: PathBuf,
    pub is_folder: bool,
    pub length: u64,
    pub changed: SystemTime,
}
