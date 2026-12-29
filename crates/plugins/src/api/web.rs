use serde::{Deserialize, Serialize};

use crate::settings::complain;

/// Something that can be sent to a page as JSON.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be sent to a page",
    label = "this cannot be written as JSON",
    note = "write `#[saved]` over your struct: it needs nothing else in Cargo.toml"
)]
pub trait Sent: Serialize {}

#[diagnostic::do_not_recommend]
impl<T: Serialize + ?Sized> Sent for T {}

/// Pages of the internet. Only those of the hosts written in the permission `web` of its `Cargo.toml`, with `https`, and only with
/// the methods and headers it lists there.
#[plugin_macros::calls(Web)]
pub trait WebHost {
    /// Asks for a page. What it answers arrives in the event `web_page`.
    #[needs(Web)]
    #[while_drawing]
    fn ask(&mut self, address: &str);

    /// Sends a text of JSON to a page. `Web.send(address, &value)` is easier.
    #[needs(Web)]
    fn send_json(&mut self, address: &str, json: &str);

    /// Opens a page in the browser of the computer, if the player accepts it. It can be of any host, with `https` or `http`.
    fn open(&mut self, address: &str);

    /// Sends a whole request, made with `Request::get(…)` or another of its methods. The answer arrives in the event `web_reply`, with
    /// its number, its text and its headers, also when the page says no.
    #[needs(Web)]
    fn request(&mut self, request: &Request);
}

const HIDDEN: &str = "…";

impl crate::api::Call {
    /// How the log of the developers writes it: the values of the headers of a request are hidden, since they can be keys.
    #[doc(hidden)]
    pub fn shown(&self) -> String {
        let Self::Web(WebCall::Request { request }) = self else { return self.written() };
        let headers = request.headers.iter().map(|(name, _)| (name.clone(), HIDDEN.to_owned())).collect();
        Self::Web(WebCall::Request { request: Request { headers, ..request.clone() } }).written()
    }
}

impl Web {
    /// Sends something to a page as JSON. What it answers arrives in the event `web_page`.
    #[track_caller]
    pub fn send<T: Sent + ?Sized>(&self, address: impl ToString, value: &T) {
        match serde_json::to_string(value) {
            Ok(json) => self.send_json(address, &json),
            Err(error) => complain(&format!("this cannot be sent to {}", address.to_string()), &error),
        }
    }
}

/// What a request does with the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    /// Reads it.
    Get,
    /// Sends something new to it.
    Post,
    /// Writes it whole.
    Put,
    /// Changes a part of it.
    Patch,
    /// Deletes it.
    Delete,
}

impl Method {
    /// Whether it sends a body: `Post`, `Put` and `Patch` do.
    pub fn sends_a_body(self) -> bool {
        matches!(self, Self::Post | Self::Put | Self::Patch)
    }
}

/// What a request sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// A text of JSON, sent as `application/json`.
    Json(String),
    /// A plain text, sent as `text/plain`.
    Text(String),
}

/// A request to a page: `Web.request(&Request::post("https://example.com/notes").json(&note))`.
///
/// The client checks it before it leaves: its host, its method and its headers are those the permission `web` of `Cargo.toml`
/// declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// What it does.
    pub method: Method,
    /// The address.
    pub address: String,
    /// The names and values added to the address after `?`, escaped by the client.
    pub query: Vec<(String, String)>,
    /// Its own headers.
    pub headers: Vec<(String, String)>,
    /// What it sends.
    pub body: Option<Body>,
    /// A text of yours that comes back in the answer, to tell answers apart.
    pub tag: String,
}

impl Request {
    /// A request that does this to an address.
    pub fn new(method: Method, address: impl ToString) -> Self {
        Self { method, address: address.to_string(), query: Vec::new(), headers: Vec::new(), body: None, tag: String::new() }
    }

    /// Reads a page.
    pub fn get(address: impl ToString) -> Self {
        Self::new(Method::Get, address)
    }

    /// Sends something new to a page.
    pub fn post(address: impl ToString) -> Self {
        Self::new(Method::Post, address)
    }

    /// Writes a page whole.
    pub fn put(address: impl ToString) -> Self {
        Self::new(Method::Put, address)
    }

    /// Changes a part of a page.
    pub fn patch(address: impl ToString) -> Self {
        Self::new(Method::Patch, address)
    }

    /// Deletes a page.
    pub fn delete(address: impl ToString) -> Self {
        Self::new(Method::Delete, address)
    }

    /// Sends something as JSON.
    #[track_caller]
    pub fn json<T: Sent + ?Sized>(mut self, value: &T) -> Self {
        match serde_json::to_string(value) {
            Ok(json) => self.body = Some(Body::Json(json)),
            Err(error) => complain(&format!("this cannot be sent to {}", self.address), &error),
        }
        self
    }

    /// Sends a plain text.
    pub fn text(mut self, text: impl ToString) -> Self {
        self.body = Some(Body::Text(text.to_string()));
        self
    }

    /// Adds `name=value` after the `?` of the address. The client escapes them.
    pub fn query(mut self, name: impl ToString, value: impl ToString) -> Self {
        self.query.push((name.to_string(), value.to_string()));
        self
    }

    /// Adds a header. `Accept`, `User-Agent`, `If-None-Match` and `If-Modified-Since` go always; any other,
    /// such as `Authorization`, only when the permission `web` lists it in `headers`.
    pub fn header(mut self, name: impl ToString, value: impl ToString) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    /// A text of yours that comes back in `reply.tag`.
    pub fn tag(mut self, tag: impl ToString) -> Self {
        self.tag = tag.to_string();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Call;

    #[test]
    fn the_log_shows_which_headers_a_request_has_but_not_what_they_say() {
        let request = Request::get("https://example.com/me").header("Authorization", "Bearer s3cret").header("Accept", "text/plain");
        let shown = Call::Web(WebCall::Request { request }).shown();
        assert!(shown.contains("https://example.com/me") && shown.contains(r#"("Authorization", "…")"#), "{shown}");
        assert!(!shown.contains("s3cret") && !shown.contains("text/plain"), "{shown}");
        assert_eq!(Call::Web(WebCall::Ask { address: "https://example.com".into() }).shown(), r#"Web.ask("https://example.com")"#);
    }
}
