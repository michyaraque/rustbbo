use std::collections::{BTreeMap, HashSet};
use std::sync::{Mutex, OnceLock};

use ahash::AHashMap;
use serde::Deserialize;

pub const FORMAT: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    Text(String),
    Int(i32),
}

#[derive(Debug, Clone)]
pub struct Hello {
    pub release: String,
    pub kind: String,
    pub capabilities: Vec<Capability>,
}

#[derive(Debug)]
pub struct Protocol {
    events: AHashMap<u16, &'static str>,
    composers: AHashMap<&'static str, u16>,
    pub hello: Hello,
    pub subprotocol: String,
    pub key: Option<String>,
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

pub const BUILT_IN_RELEASE: &str = "145";
const BUILT_IN: &str = include_str!("../protocols/145.json");

impl Protocol {
    pub fn built_in() -> Self {
        Self::from_json(BUILT_IN).expect("built-in protocol")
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
            hello: Hello { release: file.release.build, kind: handshake.client_type, capabilities: handshake.capabilities.into_iter().map(Capability::Text).collect() },
            subprotocol,
            key: Some(key),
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
        self.key.as_deref().is_some_and(|k| !k.is_empty())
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
        assert_eq!(p.hello.capabilities, vec![Capability::Text("cap_one".into()), Capability::Text("cap_two".into())]);
        assert_eq!(p.subprotocol, "fixture-sub");
        assert_eq!(p.key.as_deref(), Some("AB12CD34"));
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
