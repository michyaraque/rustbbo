#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    #[error("http status {0}")]
    Status(u16),
    #[error("{0}")]
    Transport(String),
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
pub enum Method {
    Get,
    Post,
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
pub struct Usage {
    pub memory: u64,
    pub cpu: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkHandler<'a> {
    pub scheme: &'a str,
    pub argument: &'a str,
    pub name: &'a str,
}
