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
