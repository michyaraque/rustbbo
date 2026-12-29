//! What a whole request of a plugin may carry, the same in the client and in the pretend one of the tests.

use crate::api::{Body, Method, Request};
use crate::hosts;

/// The bytes of the largest body a plugin sends.
pub const LARGEST_BODY: usize = 256 << 10;
/// The most headers of its own a request has.
pub const MOST_HEADERS: usize = 16;
/// The most names of the query a request has.
pub const MOST_QUERY: usize = 32;
/// The letters of the longest tag.
pub const LONGEST_TAG: usize = 200;
/// The letters of the longest header a plugin writes.
pub const LONGEST_HEADER: usize = 512;
/// Every method, in the order `Cargo.toml` lists them.
pub const METHODS: [Method; 5] = [Method::Get, Method::Post, Method::Put, Method::Patch, Method::Delete];
/// What a plugin does with its pages when its web lists no methods: what `Web.ask` and `Web.send` do.
pub const PLAIN_METHODS: [Method; 2] = [Method::Get, Method::Post];

const OWN_HEADERS: [&str; 4] = ["accept", "user-agent", "if-none-match", "if-modified-since"];
const READABLE: [&str; 5] = ["content-type", "retry-after", "etag", "last-modified", "location"];
const READABLE_FAMILY: &str = "x-ratelimit-";
const FORBIDDEN: [&str; 17] = [
    "host",
    "cookie",
    "cookie2",
    "origin",
    "referer",
    "content-length",
    "content-type",
    "transfer-encoding",
    "connection",
    "keep-alive",
    "upgrade",
    "te",
    "trailer",
    "expect",
    "via",
    "date",
    "accept-encoding",
];
const FORBIDDEN_FAMILIES: [&str; 4] = ["proxy-", "x-forwarded-", "sec-", "access-control-"];

/// The name of a method in `Cargo.toml`.
pub fn method_name(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Patch => "PATCH",
        Method::Delete => "DELETE",
    }
}

/// The method with this name in `Cargo.toml`.
pub fn method_named(name: &str) -> Option<Method> {
    METHODS.into_iter().find(|&method| method_name(method) == name)
}

/// Whether a name can be the name of a header.
pub fn is_header_name(name: &str) -> bool {
    let is_token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !name.is_empty() && name.len() <= 64 && name.bytes().all(is_token)
}

/// Whether a value can be the value of a header.
pub fn is_header_value(value: &str) -> bool {
    value.len() <= LONGEST_HEADER && value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
}

/// Whether a plugin can never write this header, because it changes where or how the request travels.
pub fn is_forbidden_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    FORBIDDEN.contains(&name.as_str()) || FORBIDDEN_FAMILIES.iter().any(|family| name.starts_with(family))
}

/// Whether every request of a plugin may write this header, without listing it in `Cargo.toml`.
pub fn is_own_header(name: &str) -> bool {
    OWN_HEADERS.iter().any(|own| own.eq_ignore_ascii_case(name))
}

/// Whether a plugin may read this header of a reply.
pub fn is_readable_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    READABLE.contains(&name.as_str()) || name.starts_with(READABLE_FAMILY)
}

/// A text written so that it can go after `?` in an address.
pub fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

/// The address with the query of the request in it, before the `#` that only the browser reads.
pub fn with_query(address: &str, query: &[(String, String)]) -> String {
    let (page, fragment) = address.split_once('#').map_or((address, None), |(page, fragment)| (page, Some(fragment)));
    let mut whole = page.to_owned();
    for (at, (name, value)) in query.iter().enumerate() {
        let joint = if at == 0 && !page.contains('?') { '?' } else { '&' };
        whole.push(joint);
        whole.push_str(&escaped(name));
        whole.push('=');
        whole.push_str(&escaped(value));
    }
    if let Some(fragment) = fragment {
        whole.push('#');
        whole.push_str(fragment);
    }
    whole
}

fn shape_refusal(request: &Request) -> Option<String> {
    if request.tag.chars().count() > LONGEST_TAG {
        return Some(format!("its tag has more than {LONGEST_TAG} letters"));
    }
    if request.body.is_some() && !request.method.sends_a_body() {
        let method = match request.method {
            Method::Get => "Request::get",
            _ => "Request::delete",
        };
        return Some(format!("{method} sends nothing: use Request::post, put or patch to send a body"));
    }
    let size = match &request.body {
        Some(Body::Json(text) | Body::Text(text)) => text.len(),
        None => 0,
    };
    if size > LARGEST_BODY {
        return Some(format!("it sends more than {} KB", LARGEST_BODY >> 10));
    }
    if request.headers.len() > MOST_HEADERS || request.query.len() > MOST_QUERY {
        return Some(format!("it has more than {MOST_HEADERS} headers or {MOST_QUERY} names in the query"));
    }
    if let Some((name, _)) = request.headers.iter().find(|(name, _)| !is_header_name(name)) {
        return Some(format!("{name:?} is not the name of a header"));
    }
    if let Some((name, _)) = request.headers.iter().find(|(_, value)| !is_header_value(value)) {
        return Some(format!("the header {name} is longer than {LONGEST_HEADER} letters or has a letter that cannot go in a header"));
    }
    request.address.is_empty().then(|| "the request has no address".to_owned())
}

/// Where the permission `web` of a plugin lets it go, and what it may do there.
#[doc(hidden)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Network {
    /// The hosts it reaches.
    pub hosts: Vec<String>,
    /// What it may do with their pages.
    pub methods: Vec<Method>,
    /// The headers it may write besides those every request may.
    pub headers: Vec<String>,
}

impl Network {
    /// What a plugin may do with the hosts, methods and headers of its `Cargo.toml`: without methods, `GET` and `POST`.
    pub fn declared(hosts: Vec<String>, methods: Vec<Method>, headers: Vec<String>) -> Self {
        let methods = if methods.is_empty() && !hosts.is_empty() { PLAIN_METHODS.to_vec() } else { methods };
        Self { hosts, methods, headers }
    }

    /// Whether it reaches nothing.
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty() && self.methods.is_empty() && self.headers.is_empty()
    }

    fn lists_header(&self, name: &str) -> bool {
        self.headers.iter().any(|listed| listed.eq_ignore_ascii_case(name))
    }

    /// Why a request of the plugin cannot do this to the pages, and what to write in `Cargo.toml`.
    pub fn method_refusal(&self, method: Method) -> Option<String> {
        if self.methods.contains(&method) {
            return None;
        }
        let wanted = METHODS.into_iter().filter(|&known| known == method || self.methods.contains(&known));
        let written: Vec<String> = wanted.map(|known| format!("\"{}\"", method_name(known))).collect();
        Some(format!("write methods = [{}] in the web of Cargo.toml", written.join(", ")))
    }

    /// Why a request of the plugin cannot write this header, and what to write in `Cargo.toml`.
    pub fn header_refusal(&self, name: &str) -> Option<String> {
        if is_forbidden_header(name) {
            return Some(format!("a plugin can never write the header {name}: it changes where or how the request travels"));
        }
        (!is_own_header(name) && !self.lists_header(name)).then(|| format!("add \"{name}\" to the headers of web in Cargo.toml"))
    }

    /// Why the plugin cannot do this to an address, and what to write in `Cargo.toml`.
    pub fn refusal(&self, method: Method, address: &str) -> Option<String> {
        hosts::refusal(address, &self.hosts).or_else(|| self.method_refusal(method))
    }

    /// Why a whole request cannot leave, and what to change. Its address is checked as it travels, with the query in it.
    pub fn request_refusal(&self, request: &Request) -> Option<String> {
        shape_refusal(request)
            .or_else(|| self.refusal(request.method, &with_query(&request.address, &request.query)))
            .or_else(|| request.headers.iter().find_map(|(name, _)| self.header_refusal(name)))
    }

    /// What it reaches that the known one does not.
    pub fn beyond(&self, known: &Self) -> Self {
        Self {
            hosts: self.hosts.iter().filter(|host| !known.hosts.contains(host)).cloned().collect(),
            methods: self.methods.iter().copied().filter(|method| !known.methods.contains(method)).collect(),
            headers: self.headers.iter().filter(|header| !known.lists_header(header)).cloned().collect(),
        }
    }

    /// Whether it reaches everything the other one reaches.
    pub fn covers(&self, other: &Self) -> bool {
        other.beyond(self).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::LONGEST_ADDRESS;

    fn network(methods: &[Method], headers: &[&str]) -> Network {
        Network::declared(vec!["example.com".to_owned()], methods.to_vec(), headers.iter().map(|&header| header.to_owned()).collect())
    }

    #[test]
    fn the_query_is_escaped_and_joined() {
        let query = [("q".to_owned(), "a b&c".to_owned()), ("n".to_owned(), "ñ".to_owned())];
        assert_eq!(with_query("https://example.com/s", &query), "https://example.com/s?q=a%20b%26c&n=%C3%B1");
        assert_eq!(with_query("https://example.com/s?x=1", &query[..1]), "https://example.com/s?x=1&q=a%20b%26c");
        assert_eq!(with_query("https://example.com/s#top", &query[..1]), "https://example.com/s?q=a%20b%26c#top", "the server gets it");
        assert_eq!(with_query("https://example.com/s?x=1#a?b", &query[..1]), "https://example.com/s?x=1&q=a%20b%26c#a?b");
    }

    #[test]
    fn the_address_is_measured_with_its_query() {
        let plain = network(&[], &[]);
        let huge = Request::get("https://example.com/a").query("said", "a".repeat(6 << 20));
        assert!(plain.request_refusal(&huge).is_some_and(|why| why.contains("more than")), "a 6 MB address");
        let escaped = Request::get("https://example.com/a").query("said", "ñ".repeat(LONGEST_ADDRESS / 4));
        assert!(plain.request_refusal(&escaped).is_some(), "as it travels, escaped");
        assert_eq!(plain.request_refusal(&Request::get("https://example.com/a").query("said", "hi")), None);
    }

    #[test]
    fn only_some_headers_are_written_and_read() {
        assert!(is_own_header("User-Agent") && is_own_header("accept") && !is_own_header("Authorization"));
        assert!(is_readable_header("Retry-After") && is_readable_header("X-RateLimit-Reset-After") && !is_readable_header("set-cookie"));
        for name in ["Host", "cookie", "Proxy-Authorization", "X-Forwarded-For", "Sec-Fetch-Site", "Content-Length", "Connection"] {
            assert!(is_forbidden_header(name), "{name}");
        }
        assert!(!is_forbidden_header("Authorization") && !is_forbidden_header("X-Api-Key"));
        assert!(is_header_name("X-Api-Key") && !is_header_name("X Api") && !is_header_name("a:b") && !is_header_name(""));
        assert!(is_header_value("Bot abc.def") && !is_header_value("a\r\nHost: x"));
    }

    #[test]
    fn a_method_is_written_in_cargo_toml_as_it_travels() {
        for method in METHODS {
            assert_eq!(method_named(method_name(method)), Some(method));
            assert_eq!(serde_json::to_value(method).expect("a name"), method_name(method));
        }
        assert_eq!((method_named("get"), method_named("HEAD")), (None, None));
    }

    #[test]
    fn a_request_is_refused_before_it_leaves_with_what_to_change() {
        let plain = network(&[], &[]);
        let fine = Request::post("https://example.com/a").json(&[1, 2]).header("Accept", "application/json").tag("first");
        assert_eq!(plain.request_refusal(&fine), None);
        let refused = |request: Request| plain.request_refusal(&request).unwrap_or_default();
        assert!(refused(Request::get("https://example.com").text("x")).contains("sends nothing"));
        assert!(refused(Request::get("https://example.com").header("Accept", "a\nb")).contains("cannot go in a header"));
        assert!(refused(Request::get("https://example.com").header("X Api", "a")).contains("not the name of a header"));
        assert!(refused(Request::get("http://example.com")).contains("https://"));
        assert!(refused(Request::get("")).contains("no address"));
        assert!(refused(Request::post("https://example.com").text("a".repeat(LARGEST_BODY + 1))).contains("KB"));
        assert!(refused(Request::get("https://other.example")).contains("add \"other.example\" to the hosts"));
    }

    #[test]
    fn a_plugin_does_only_what_its_web_lists() {
        let plain = network(&[], &[]);
        assert_eq!((plain.methods.as_slice(), plain.refusal(Method::Post, "https://example.com")), (PLAIN_METHODS.as_slice(), None));
        let delete = Request::delete("https://example.com/a/1");
        assert_eq!(
            plain.request_refusal(&delete).as_deref(),
            Some("write methods = [\"GET\", \"POST\", \"DELETE\"] in the web of Cargo.toml")
        );
        let bot = network(&[Method::Get, Method::Delete], &["Authorization"]);
        assert_eq!(bot.request_refusal(&delete.clone().header("authorization", "Bot x")), None);
        assert!(bot.refusal(Method::Post, "https://example.com").is_some_and(|why| why.contains("[\"GET\", \"POST\", \"DELETE\"]")));
        let key = Request::get("https://example.com").header("X-Api-Key", "x");
        assert_eq!(bot.request_refusal(&key).as_deref(), Some("add \"X-Api-Key\" to the headers of web in Cargo.toml"));
        let cookie = network(&[], &["Cookie"]).request_refusal(&Request::get("https://example.com").header("Cookie", "a=b"));
        assert!(cookie.is_some_and(|why| why.contains("can never write the header Cookie")));
        assert!(Network::declared(Vec::new(), Vec::new(), Vec::new()).is_empty());
    }

    #[test]
    fn what_is_new_and_what_is_covered_are_compared_whatever_the_case_of_a_header() {
        let had = network(&[], &["authorization"]);
        let now = Network {
            hosts: vec!["example.com".into(), "api.example.com".into()],
            ..network(&[Method::Get, Method::Delete], &["Authorization"])
        };
        let new = now.beyond(&had);
        assert_eq!((new.hosts, new.methods, new.headers), (vec!["api.example.com".to_owned()], vec![Method::Delete], Vec::new()));
        assert!(now.covers(&network(&[Method::Get], &["AUTHORIZATION"])) && !had.covers(&now) && had.covers(&Network::default()));
    }
}
