use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Something that can be read from the JSON of a page.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be read from a page",
    label = "this cannot be read from JSON",
    note = "write `#[saved]` over your struct: it needs nothing else in Cargo.toml"
)]
pub trait Received: DeserializeOwned {}

#[diagnostic::do_not_recommend]
impl<T: DeserializeOwned> Received for T {}

/// What a page answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    /// It worked, and this is what it sent.
    Fine(Vec<u8>),
    /// The page said no, with this number: 404 when it does not exist.
    Refused(u16),
    /// It was not possible to ask, and why.
    Failed(String),
}

/// A page you asked for with `Web.ask` or `Web.send` has answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebPage {
    /// The address, as you wrote it.
    pub address: String,
    /// What it answered.
    pub answer: Answer,
}

/// A request you sent with `Web.request` has answered, also when its page said no.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebReply {
    /// The address, as you wrote it.
    pub address: String,
    /// The tag of the request.
    pub tag: String,
    /// The number the page answered with: 200 when it worked, 404 when it does not exist, 429 when it is asked too often. It is 0 when
    /// nothing answered, and `failure` says why.
    pub status: u16,
    /// What it sent.
    pub body: Vec<u8>,
    /// Its headers that a plugin may read, with the name in lower case: `content-type`, `retry-after`, `x-ratelimit-…`, `etag`,
    /// `last-modified` and `location`.
    pub headers: Vec<(String, String)>,
    /// Why nothing answered, or why the client did not send it.
    pub failure: Option<String>,
}

impl WebReply {
    /// Whether it worked: a number from 200 to 299.
    pub fn is_fine(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Its text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Its data, when it is JSON as expected: `let message: Option<Message> = reply.json();`. It is read also when the page said no,
    /// since many explain why in JSON.
    pub fn json<T: Received>(&self) -> Option<T> {
        serde_json::from_slice(&self.body).ok()
    }

    /// One of its headers, whatever the case of the name: `reply.header("Retry-After")`.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

impl WebPage {
    /// Its text, when it worked.
    pub fn text(&self) -> Option<String> {
        if let Answer::Fine(bytes) = &self.answer { Some(String::from_utf8_lossy(bytes).into_owned()) } else { None }
    }

    /// Its data, when it worked and it is JSON as expected: `let prices: Option<Vec<i32>> = page.json();`.
    pub fn json<T: Received>(&self) -> Option<T> {
        if let Answer::Fine(bytes) = &self.answer { serde_json::from_slice(bytes).ok() } else { None }
    }
}
