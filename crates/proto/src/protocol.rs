use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use ahash::AHashMap;
use serde::Deserialize;

pub const DEFAULT_SUBPROTOCOL: &str = "habbo-classic";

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
struct File {
    format: u32,
    #[serde(default)]
    release: Option<String>,
    #[serde(default)]
    subprotocol: Option<String>,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    hello: Option<FileHello>,
    #[serde(default)]
    events: std::collections::HashMap<String, i64>,
    #[serde(default)]
    composers: std::collections::HashMap<String, i64>,
}

#[derive(Deserialize)]
struct FileHello {
    release: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    capabilities: Option<Vec<serde_json::Value>>,
}

const BRAND: &str = "Habbo";

pub fn short_name(name: &str) -> String {
    let base = ["MessageEvent", "MessageComposer", "Event", "Composer"].iter().find_map(|s| name.strip_suffix(s)).unwrap_or(name);
    base.replace(BRAND, "")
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

fn id(v: i64) -> Result<u16, ProtocolError> {
    u16::try_from(v).map_err(|_| ProtocolError::Field("message id"))
}

pub const BUILT_IN_RELEASE: &str = "134";
const BUILT_IN: &str = include_str!("../protocols/134.json");

impl Protocol {
    pub fn built_in() -> Self {
        Self::from_json(BUILT_IN).expect("built-in protocol")
    }

    pub fn from_json(text: &str) -> Result<Self, ProtocolError> {
        let file: File = serde_json::from_str(text)?;
        if file.format != 1 {
            return Err(ProtocolError::Format(file.format));
        }
        let subprotocol = file.subprotocol.unwrap_or_else(|| DEFAULT_SUBPROTOCOL.into());
        if subprotocol.is_empty() || !subprotocol.bytes().all(|b| b.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?={}".contains(&b)) {
            return Err(ProtocolError::Field("subprotocol"));
        }
        let key = file.key.map(|k| k.trim().to_string());
        if key.as_deref().is_some_and(|k| !k.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err(ProtocolError::Field("key"));
        }
        let events =
            file.events.iter().map(|(n, &v)| Ok::<_, ProtocolError>((id(v)?, intern(&short_name(n))))).collect::<Result<_, _>>()?;
        let composers =
            file.composers.iter().map(|(n, &v)| Ok::<_, ProtocolError>((intern(&short_name(n)), id(v)?))).collect::<Result<_, _>>()?;
        let hello = file.hello.unwrap_or(FileHello { release: None, kind: None, capabilities: None });
        let capabilities = hello
            .capabilities
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| match v {
                serde_json::Value::String(s) => Some(Capability::Text(s)),
                serde_json::Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()).map(Capability::Int),
                _ => None,
            })
            .collect();
        Ok(Self {
            events,
            composers,
            hello: Hello {
                release: hello.release.or(file.release).unwrap_or_default(),
                kind: hello.kind.unwrap_or_else(|| "FLASH34".into()),
                capabilities,
            },
            subprotocol,
            key: key.or_else(|| Some(DEFAULT_KEY.into())),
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

pub const DEFAULT_KEY: &str = "C5DFF029848CD5CF4A84ADEFB2DA6685704920D5EBE8850B82C419A97B95302DE3B8021F37719FEBD4B3516E04D1E4702E74C468C9FF4BBBB5DD44A1E3A08687EDBEF7C30A176F7C8C83226A77F7982F7442D884D8149E924C486F43035C07B9167EA998416919DA4116D5E0598C11BA1542B4160136F04135C06EDF80170245E73C0DAD63895F52DCED3735582C5852744C8EC40AF576F26A9C8DC5B64ED3DAD40EFAAC6A76A1F5C2A422A8A4691F8991356467BDA61E1D34D0F35531058C8F741E4661ACFCB15C806A996AC312A8D33BF45079B89E11787537B37364749B883BDBFDE51A1A55086CF16159F5DEBCC76342AC2EF6950DA0C70C5845C97DFD49";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_and_hello() {
        let p = Protocol::from_json(
            r#"{"format":1,"release":"r1","hello":{"type":"FLASH34","capabilities":["a",3]},
                "events":{"UsersMessageEvent":3154,"PingMessageEvent":2977,"InitDiffieHandshakeEvent":1941},
                "composers":{"ChatMessageComposer":1793,"AcceptTradingComposer":1915,"GetHabboGroupBadgesMessageComposer":959}}"#,
        )
        .unwrap();
        assert_eq!(p.event_name(3154), Some("Users"));
        assert_eq!(p.event_name(1941), Some("InitDiffieHandshake"));
        assert_eq!(p.composer_id("Chat"), Some(1793));
        assert_eq!(p.composer_id("AcceptTrading"), Some(1915));
        assert_eq!(p.composer_id("GetGroupBadges"), Some(959));
        assert_eq!(p.hello.release, "r1");
        assert_eq!(p.hello.capabilities, vec![Capability::Text("a".into()), Capability::Int(3)]);
        assert_eq!(p.subprotocol, DEFAULT_SUBPROTOCOL);
        assert!(p.exchange_enabled());
        assert!(std::ptr::eq(intern("Users"), p.event_name(3154).unwrap()));
    }

    #[test]
    fn empty_key_disables_exchange() {
        let p = Protocol::from_json(r#"{"format":1,"key":""}"#).unwrap();
        assert!(!p.exchange_enabled());
        assert!(Protocol::from_json(r#"{"format":2}"#).is_err());
    }
}
