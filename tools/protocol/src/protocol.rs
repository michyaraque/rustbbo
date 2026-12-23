use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::usage::Site;

pub const FORMAT: u32 = 2;
const KEY_LINE: usize = 64;
const BRAND: &str = "Habbo";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub release: String,
    pub kind: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEntry {
    pub id: u16,
    pub class_var: String,
    pub primary: String,
    pub detail: String,
    pub tokens: Vec<String>,
    pub sites: Vec<Site>,
}

#[derive(Debug, Clone)]
pub struct Extract {
    pub release: String,
    pub hello: Hello,
    pub key: String,
    pub subprotocol: String,
    pub events: Vec<MessageEntry>,
    pub composers: Vec<MessageEntry>,
    pub hello_composer_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub major: u32,
    pub build: String,
}

impl Release {
    pub fn parse(build: &str) -> Result<Self, Error> {
        let major = build
            .split_once('_')
            .and_then(|(major, _)| major.parse::<u32>().ok())
            .ok_or_else(|| Error::msg(format!("release {build} has no numeric major")))?;
        Ok(Self { major, build: build.to_string() })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handshake {
    pub subprotocol: String,
    pub client_type: String,
    pub capabilities: Vec<String>,
    #[serde(with = "key_lines")]
    pub rsa_modulus: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtocolFile {
    pub format: u32,
    pub release: Release,
    pub handshake: Handshake,
    pub incoming: BTreeMap<String, u16>,
    pub outgoing: BTreeMap<String, u16>,
}

impl ProtocolFile {
    pub fn for_extract(extract: &Extract, incoming: BTreeMap<String, u16>, outgoing: BTreeMap<String, u16>) -> Result<Self, Error> {
        let file = Self {
            format: FORMAT,
            release: Release::parse(&extract.release)?,
            handshake: Handshake {
                subprotocol: extract.subprotocol.clone(),
                client_type: extract.hello.kind.clone(),
                capabilities: extract.hello.capabilities.clone(),
                rsa_modulus: extract.key.clone(),
            },
            incoming,
            outgoing,
        };
        file.validate()?;
        Ok(file)
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self.format != FORMAT {
            return Err(Error::msg(format!("unsupported protocol format {}", self.format)));
        }
        if Release::parse(&self.release.build)?.major != self.release.major {
            return Err(Error::msg(format!("release major {} does not match {}", self.release.major, self.release.build)));
        }
        if self.handshake.capabilities.iter().any(String::is_empty) {
            return Err(Error::msg("empty hello capability"));
        }
        if !self.handshake.rsa_modulus.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::msg("RSA modulus is not hexadecimal"));
        }
        for (label, messages) in [("incoming", &self.incoming), ("outgoing", &self.outgoing)] {
            let mut ids = HashSet::new();
            for (name, id) in messages {
                if !ids.insert(*id) {
                    return Err(Error::msg(format!("{label} id {id} is named twice, the second time as {name}")));
                }
            }
        }
        Ok(())
    }
}

pub fn short_name(name: &str) -> String {
    let base = ["MessageEvent", "MessageComposer", "Event", "Composer"].iter().find_map(|suffix| name.strip_suffix(suffix)).unwrap_or(name);
    base.replace(BRAND, "")
}

mod key_lines {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::KEY_LINE;

    pub fn serialize<S: Serializer>(key: &str, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(key.as_bytes().chunks(KEY_LINE).map(|line| std::str::from_utf8(line).unwrap_or_default()))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        Ok(Vec::<String>::deserialize(deserializer)?.concat())
    }
}
