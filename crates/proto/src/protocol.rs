use std::collections::{BTreeMap, HashSet};
use std::sync::{Mutex, OnceLock};

use ahash::AHashMap;
use serde::Deserialize;

pub const FORMAT: u32 = 2;

#[derive(Debug, Clone)]
pub struct Hello {
    pub release: String,
    pub kind: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug)]
pub struct Protocol {
    events: AHashMap<u16, &'static str>,
    composers: AHashMap<&'static str, u16>,
    pub hello: Hello,
    pub subprotocol: String,
    pub key: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("not a protocol file: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported protocol format {0}")]
    Format(u32),
    #[error("invalid {0}")]
    Field(&'static str),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    release: FileRelease,
    handshake: FileHandshake,
    incoming: BTreeMap<String, u16>,
    outgoing: BTreeMap<String, u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRelease {
    major: u32,
    build: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileHandshake {
    subprotocol: String,
    client_type: String,
    capabilities: Vec<String>,
    rsa_modulus: Vec<String>,
}

pub fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap();
    if let Some(&n) = names.get(name) {
        return n;
    }
    let leaked: &'static str = Box::leak(name.into());
    names.insert(leaked);
    leaked
}

fn unique_ids(messages: &BTreeMap<String, u16>) -> Result<(), ProtocolError> {
    let mut ids = HashSet::with_capacity(messages.len());
    if messages.values().all(|id| ids.insert(*id)) { Ok(()) } else { Err(ProtocolError::Field("message id")) }
}

include!(concat!(env!("OUT_DIR"), "/protocols.rs"));

const MAIN_HOTEL: &str = "com";

fn listed<'a>(list: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    list.iter().find(|(listed, _)| *listed == name).map(|(_, value)| *value)
}

impl Protocol {
    pub fn of_hotel(hotel: &str) -> Self {
        let release = listed(HOTELS, hotel).or_else(|| listed(HOTELS, MAIN_HOTEL));
        let file = release.and_then(|release| listed(PROTOCOLS, release)).expect("every hotel has its protocol");
        Self::from_json(file).expect("the protocol of the hotel is valid")
    }

    pub fn from_json(text: &str) -> Result<Self, ProtocolError> {
        let file: File = serde_json::from_str(text)?;
        if file.format != FORMAT {
            return Err(ProtocolError::Format(file.format));
        }
        if file.release.build.split_once('_').and_then(|(major, _)| major.parse::<u32>().ok()) != Some(file.release.major) {
            return Err(ProtocolError::Field("release"));
        }
        let handshake = file.handshake;
        let subprotocol = handshake.subprotocol;
        if subprotocol.is_empty() || !subprotocol.bytes().all(|b| b.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?={}".contains(&b)) {
            return Err(ProtocolError::Field("subprotocol"));
        }
        let key = handshake.rsa_modulus.concat();
        if !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ProtocolError::Field("key"));
        }
        if handshake.capabilities.iter().any(String::is_empty) {
            return Err(ProtocolError::Field("capabilities"));
        }
        unique_ids(&file.incoming)?;
        unique_ids(&file.outgoing)?;
        Ok(Self {
            events: file.incoming.iter().map(|(name, &id)| (id, intern(name))).collect(),
            composers: file.outgoing.iter().map(|(name, &id)| (intern(name), id)).collect(),
            hello: Hello { release: file.release.build, kind: handshake.client_type, capabilities: handshake.capabilities },
            subprotocol,
            key,
        })
    }

    pub fn event_name(&self, id: u16) -> Option<&'static str> {
        self.events.get(&id).copied()
    }

    pub fn composer_id(&self, name: &str) -> Option<u16> {
        self.composers.get(name).copied()
    }

    pub fn event_id(&self, name: &str) -> Option<u16> {
        self.events.iter().find(|(_, n)| **n == name).map(|(id, _)| *id)
    }

    pub fn composer_name(&self, id: u16) -> Option<&'static str> {
        self.composers.iter().find(|(_, i)| **i == id).map(|(n, _)| *n)
    }

    pub fn exchange_enabled(&self) -> bool {
        !self.key.is_empty()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn file(key: &str, incoming: &str) -> String {
        format!(
            r#"{{"format":2,"release":{{"major":1,"build":"1_fixture-js-a"}},
                "handshake":{{"subprotocol":"fixture-sub","client_type":"FLASH34","capabilities":["cap_one","cap_two"],"rsa_modulus":[{key}]}},
                "incoming":{{{incoming}}},
                "outgoing":{{"Chat":1793,"AcceptTrading":1915,"GetGroupBadges":959}}}}"#
        )
    }

    #[test]
    fn parses_names_and_handshake() {
        let p = Protocol::from_json(&file(r#""AB12","CD34""#, r#""Users":3154,"Ping":2977,"InitDiffieHandshake":1941"#)).unwrap();
        assert_eq!(p.event_name(3154), Some("Users"));
        assert_eq!(p.event_name(1941), Some("InitDiffieHandshake"));
        assert_eq!(p.composer_id("Chat"), Some(1793));
        assert_eq!(p.composer_id("GetGroupBadges"), Some(959));
        assert_eq!(p.hello.release, "1_fixture-js-a");
        assert_eq!(p.hello.kind, "FLASH34");
        assert_eq!(p.hello.capabilities, vec!["cap_one".to_string(), "cap_two".to_string()]);
        assert_eq!(p.subprotocol, "fixture-sub");
        assert_eq!(p.key, "AB12CD34");
        assert!(p.exchange_enabled());
        assert!(std::ptr::eq(intern("Users"), p.event_name(3154).unwrap()));
    }

    #[test]
    fn empty_key_disables_exchange() {
        let p = Protocol::from_json(&file("", r#""Ping":2977"#)).unwrap();
        assert!(!p.exchange_enabled());
    }

    #[test]
    fn rejects_invalid_files() {
        assert!(Protocol::from_json(&file("", r#""Ping":2977,"Pong":2977"#)).is_err());
        assert!(Protocol::from_json(&file(r#""XYZ""#, r#""Ping":2977"#)).is_err());
        assert!(Protocol::from_json(&file("", r#""Ping":2977"#).replace(r#""major":1"#, r#""major":2"#)).is_err());
        assert!(Protocol::from_json(&file("", r#""Ping":2977"#).replace(r#""format":2"#, r#""format":3"#)).is_err());
        assert!(Protocol::from_json(&file("", r#""Ping":2977"#).replace(r#""format":2"#, r#""format":2,"extra":0"#)).is_err());
    }

    #[test]
    fn every_hotel_speaks_the_release_it_runs() {
        for (hotel, release) in HOTELS {
            let protocol = Protocol::of_hotel(hotel);
            assert_eq!(protocol.hello.release.split('_').next(), Some(*release), "{hotel}");
            assert!(protocol.composer_id("ClientHello").is_some() && protocol.exchange_enabled(), "{hotel}");
        }
        assert_eq!(Protocol::of_hotel("nowhere").hello.release, Protocol::of_hotel(MAIN_HOTEL).hello.release);
    }

    #[test]
    fn every_protocol_file_parses() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("protocols");
        let mut found = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let Some(stem) = path.file_stem().and_then(|name| name.to_str()) else { continue };
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            Protocol::from_json(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            found += 1;
        }
        assert!(found >= 1);
    }
}
