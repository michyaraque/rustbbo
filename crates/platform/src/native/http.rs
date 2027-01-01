use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use super::trust;
use crate::exchange::{Call, Method, Reply, RequestError, Route};

const MAX_BODY: u64 = 64 << 20;
const MOST_REPLY_HEADERS: usize = 64;
const TIMEOUT: Duration = Duration::from_secs(60);
const STRANGER_TIMEOUT: Duration = Duration::from_secs(15);
const KEPT_CONNECTIONS: usize = 32;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0 Safari/537.36";

#[derive(Debug, Clone)]
pub struct Client {
    agent: ureq::Agent,
}

fn failure(error: ureq::Error) -> RequestError {
    match error {
        ureq::Error::StatusCode(status) => RequestError::Status(status),
        other => RequestError::Transport(other.to_string()),
    }
}

fn body(response: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, RequestError> {
    body_within(response, MAX_BODY)
}

fn body_within(mut response: ureq::http::Response<ureq::Body>, largest: u64) -> Result<Vec<u8>, RequestError> {
    response.body_mut().with_config().limit(largest).read_to_vec().map_err(failure)
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    let is_shared = first == 100 && (64..128).contains(&second);
    let is_reserved = first == 0 || first >= 240 || (first, second, third) == (192, 0, 0) || (first == 198 && (18..20).contains(&second));
    let is_own = address.is_private() || address.is_loopback() || address.is_link_local();
    !(is_own || is_shared || is_reserved || address.is_multicast())
}

fn inside_v6(address: Ipv6Addr) -> Option<Ipv4Addr> {
    let [.., a, b, c, d] = address.octets();
    let is_translated = address.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0];
    address.to_ipv4_mapped().or(is_translated.then_some(Ipv4Addr::new(a, b, c, d)))
}

fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => inside_v6(address).map_or_else(
            || {
                !(address.is_loopback()
                    || address.is_unspecified()
                    || address.is_multicast()
                    || address.is_unique_local()
                    || address.is_unicast_link_local())
            },
            is_public_v4,
        ),
    }
}

#[derive(Debug, Default)]
struct PublicResolver(DefaultResolver);

impl Resolver for PublicResolver {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        if config.proxy().is_some() {
            return Ok(found);
        }
        let mut public = self.empty();
        found.iter().filter(|address| is_public(address.ip())).for_each(|address| public.push(*address));
        if public.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(public) }
    }
}

#[derive(Debug, Default)]
struct OwnResolver(DefaultResolver);

impl Resolver for OwnResolver {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        let mut own = self.empty();
        found.iter().filter(|address| address.ip().is_loopback()).for_each(|address| own.push(*address));
        if own.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(own) }
    }
}

#[derive(Debug, Clone)]
pub struct Stranger {
    agent: ureq::Agent,
}

impl Default for Stranger {
    fn default() -> Self {
        Self::patient(Route::Internet, STRANGER_TIMEOUT)
    }
}

impl Stranger {
    pub fn patient(route: Route, patience: Duration) -> Self {
        let config = trust::agent().timeout_global(Some(patience)).max_redirects(0).user_agent("");
        let connector = DefaultConnector::default();
        let agent = match route {
            Route::Internet => ureq::Agent::with_parts(config.https_only(true).build(), connector, PublicResolver::default()),
            Route::ThisComputer => ureq::Agent::with_parts(config.proxy(None).build(), connector, OwnResolver::default()),
        };
        Self { agent }
    }
}

fn with_headers<B>(mut builder: ureq::RequestBuilder<B>, headers: &[(String, String)]) -> ureq::RequestBuilder<B> {
    for (name, value) in headers {
        builder = builder.header(name, value);
    }
    builder.config().http_status_as_error(false).build()
}

fn reply(response: ureq::http::Response<ureq::Body>, largest: u64) -> Result<Reply, RequestError> {
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
        .take(MOST_REPLY_HEADERS)
        .collect();
    Ok(Reply { status, headers, body: body_within(response, largest)? })
}

impl Stranger {
    pub async fn request(&self, call: &Call, largest: u64) -> Result<Reply, RequestError> {
        let Call { method, url, headers, body } = call;
        let agent = &self.agent;
        let response = match method {
            Method::Get => with_headers(agent.get(url), headers).call(),
            Method::Delete => with_headers(agent.delete(url), headers).call(),
            Method::Post => with_headers(agent.post(url), headers).send(body.as_slice()),
            Method::Put => with_headers(agent.put(url), headers).send(body.as_slice()),
            Method::Patch => with_headers(agent.patch(url), headers).send(body.as_slice()),
        };
        reply(response.map_err(failure)?, largest)
    }

    pub async fn ask(&self, url: &str, json: Option<&str>, largest: u64) -> Result<Vec<u8>, RequestError> {
        let response = match json {
            Some(json) => self.agent.post(url).header("Content-Type", "application/json").send(json),
            None => self.agent.get(url).call(),
        };
        let response = response.map_err(failure)?;
        if response.status().is_success() { body_within(response, largest) } else { Err(RequestError::Status(response.status().as_u16())) }
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Self {
        let agent = trust::agent()
            .timeout_global(Some(TIMEOUT))
            .user_agent(USER_AGENT)
            .max_idle_connections(KEPT_CONNECTIONS)
            .max_idle_connections_per_host(KEPT_CONNECTIONS)
            .build()
            .new_agent();
        Self { agent }
    }

    pub async fn get(&self, url: &str) -> Result<Vec<u8>, RequestError> {
        body(self.agent.get(url).call().map_err(failure)?)
    }

    pub async fn post_json(&self, url: &str, json: &str) -> Result<Vec<u8>, RequestError> {
        body(self.agent.post(url).header("Content-Type", "application/json").send(json).map_err(failure)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_of_the_player_is_not_the_internet() {
        for address in ["8.8.8.8", "100.63.0.1", "192.0.3.1", "2606:4700::1", "::ffff:8.8.8.8"] {
            assert!(is_public(address.parse().expect("an address")), "{address}");
        }
        for address in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:192.168.1.1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!is_public(address.parse().expect("an address")), "{address}");
        }
    }

    fn answered(status: u16, headers: &[(&str, &str)], body: &[u8]) -> ureq::http::Response<ureq::Body> {
        let mut response = ureq::http::Response::builder().status(status);
        for (name, value) in headers {
            response = response.header(*name, *value);
        }
        response.body(ureq::Body::builder().data(body.to_vec())).expect("a response")
    }

    #[test]
    fn a_refusal_keeps_its_body_and_its_headers() {
        let refused = reply(answered(429, &[("Retry-After", "3"), ("X-RateLimit-Remaining", "0")], b"slow down"), 64).expect("a reply");
        assert_eq!(refused.status, 429);
        assert_eq!(refused.body, b"slow down");
        assert!(refused.headers.contains(&("retry-after".to_owned(), "3".to_owned())), "{:?}", refused.headers);
        assert!(refused.headers.contains(&("x-ratelimit-remaining".to_owned(), "0".to_owned())));
    }

    #[test]
    fn a_reply_larger_than_allowed_is_not_read() {
        assert!(matches!(reply(answered(200, &[], &[7; 100]), 99), Err(RequestError::Transport(_))));
        let many: Vec<(String, String)> = (0..100).map(|n| (format!("x-{n}"), "v".to_owned())).collect();
        let borrowed: Vec<(&str, &str)> = many.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        assert_eq!(reply(answered(200, &borrowed, b""), 1).expect("a reply").headers.len(), MOST_REPLY_HEADERS);
    }

    #[test]
    fn every_method_keeps_away_from_this_computer() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("https://localhost:{}/", port.local_addr().expect("its address").port());
        for method in [Method::Get, Method::Post, Method::Put, Method::Patch, Method::Delete] {
            let headers = vec![("Authorization".to_owned(), "Bot x".to_owned())];
            let call = Call { method, url: url.clone(), headers, body: b"{}".to_vec() };
            let answer = pollster::block_on(Stranger::default().request(&call, 10));
            let is_refused = matches!(&answer, Err(RequestError::Transport(why)) if *why == ureq::Error::HostNotFound.to_string());
            assert!(is_refused, "{method:?} {answer:?}");
        }
        port.set_nonblocking(true).expect("a listener");
        assert!(port.accept().is_err(), "nobody knocked");
    }

    #[test]
    fn a_name_that_leads_to_this_computer_is_not_found() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!("https://localhost:{}/", port.local_addr().expect("its address").port());
        let answer = pollster::block_on(Stranger::default().ask(&address, None, 10));
        assert!(matches!(&answer, Err(RequestError::Transport(why)) if *why == ureq::Error::HostNotFound.to_string()), "{answer:?}");
        port.set_nonblocking(true).expect("a listener");
        assert!(port.accept().is_err(), "nobody knocked");
    }

    fn answering_once() -> (u16, std::thread::JoinHandle<()>) {
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let number = port.local_addr().expect("its address").port();
        let answering = std::thread::spawn(move || {
            let (mut stream, _) = port.accept().expect("a connection");
            let _ = std::io::Read::read(&mut stream, &mut [0; 1024]);
            let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            std::io::Write::write_all(&mut stream, reply).expect("a reply");
        });
        (number, answering)
    }

    #[test]
    fn only_the_way_to_this_computer_reaches_it_and_nothing_else() {
        let own = Stranger::patient(Route::ThisComputer, Duration::from_secs(5));
        let (port, answering) = answering_once();
        assert_eq!(pollster::block_on(own.ask(&format!("http://localhost:{port}/"), None, 10)), Ok(b"ok".to_vec()));
        answering.join().expect("the program answers");
        for address in ["http://192.0.2.1:80/", "https://8.8.8.8/"] {
            let answer = pollster::block_on(own.ask(address, None, 10));
            assert_eq!(answer, Err(RequestError::Transport(ureq::Error::HostNotFound.to_string())), "{address}");
        }
    }

    #[test]
    fn what_goes_to_this_computer_never_goes_through_a_proxy() {
        let own = Stranger::patient(Route::ThisComputer, Duration::from_secs(5));
        assert!(own.agent.config().proxy().is_none() && own.agent.config().max_redirects() == 0);
        assert!(Stranger::default().agent.config().https_only());
    }
}
