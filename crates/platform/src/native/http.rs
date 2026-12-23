use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::exchange::RequestError;

const MAX_BODY: u64 = 64 << 20;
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

/// Whether an address is of the internet, and not of this computer or of the network where it is.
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

/// Finds only hosts of the internet: the name of a stranger can lead to the network of the player.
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

/// Asks for pages without saying anything about the user nor following them to another place.
#[derive(Debug, Clone)]
pub struct Stranger {
    agent: ureq::Agent,
}

impl Default for Stranger {
    fn default() -> Self {
        let config =
            ureq::Agent::config_builder().timeout_global(Some(STRANGER_TIMEOUT)).https_only(true).max_redirects(0).user_agent("").build();
        Self { agent: ureq::Agent::with_parts(config, DefaultConnector::default(), PublicResolver::default()) }
    }
}

impl Stranger {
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
        let agent = ureq::Agent::config_builder()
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

    #[test]
    fn a_name_that_leads_to_this_computer_is_not_found() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!("https://localhost:{}/", port.local_addr().expect("its address").port());
        let answer = pollster::block_on(Stranger::default().ask(&address, None, 10));
        assert!(matches!(&answer, Err(RequestError::Transport(why)) if *why == ureq::Error::HostNotFound.to_string()), "{answer:?}");
        port.set_nonblocking(true).expect("a listener");
        assert!(port.accept().is_err(), "nobody knocked");
    }
}
