use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

const SECURE: &str = "https://";
const PLAIN: &str = "http://";
const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const VERSION: &str = "/v1";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    #[default]
    Anthropic,
    Compatible,
    ThisComputer,
    ClaudeCode,
}

impl Provider {
    pub fn needs_a_key(self) -> bool {
        self == Self::Anthropic
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressFault {
    #[error("it has to begin with https://")]
    NotSecure,
    #[error("it has to be localhost or 127.0.0.1 with its port")]
    NotThisComputer,
    #[error("it has a letter that does not go in an address")]
    Unreadable,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    pub fn new(text: impl Into<String>) -> Self {
        let mut text = text.into();
        let key = Self(text.trim().to_owned());
        text.zeroize();
        key
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_empty() { "Key(none)" } else { "Key(…)" })
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub provider: Provider,
    pub address: String,
    pub name: String,
}

fn authority(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

fn is_loopback(authority: &str) -> bool {
    let Some((host, port)) = authority.rsplit_once(':') else { return false };
    LOOPBACK.iter().any(|known| known.eq_ignore_ascii_case(host)) && port.parse::<u16>().is_ok_and(|port| port > 0)
}

impl Model {
    pub fn base(&self) -> Result<String, AddressFault> {
        let address = self.address.trim().trim_end_matches('/');
        if !address.bytes().all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'@' | b'?' | b'#')) {
            return Err(AddressFault::Unreadable);
        }
        let secure = address.strip_prefix(SECURE);
        let rest = match self.provider {
            Provider::Anthropic | Provider::ClaudeCode => return Ok(String::new()),
            Provider::Compatible => secure.filter(|rest| !authority(rest).is_empty()).ok_or(AddressFault::NotSecure)?,
            Provider::ThisComputer => {
                let rest = secure.or_else(|| address.strip_prefix(PLAIN));
                rest.filter(|rest| is_loopback(authority(rest))).ok_or(AddressFault::NotThisComputer)?
            }
        };
        let has_path = rest.len() > authority(rest).len();
        Ok(if has_path { address.to_owned() } else { format!("{address}{VERSION}") })
    }

    pub fn is_complete(&self, key: &Key) -> bool {
        !self.name.trim().is_empty() && self.base().is_ok() && !(self.provider.needs_a_key() && key.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(provider: Provider, address: &str) -> Result<String, AddressFault> {
        Model { provider, address: address.into(), name: "m".into() }.base()
    }

    #[test]
    fn an_address_of_the_internet_is_secure_and_gets_its_version() {
        assert_eq!(base(Provider::Compatible, "https://ai.example/api/v1/").as_deref(), Ok("https://ai.example/api/v1"));
        assert_eq!(base(Provider::Compatible, "https://ai.example").as_deref(), Ok("https://ai.example/v1"));
        for wrong in ["http://ai.example", "ai.example", "https://", "", "http://localhost:11434"] {
            assert_eq!(base(Provider::Compatible, wrong), Err(AddressFault::NotSecure), "{wrong}");
        }
        for wrong in ["https://a b", "https://user@ai.example", "https://ai.example?x=1"] {
            assert_eq!(base(Provider::Compatible, wrong), Err(AddressFault::Unreadable), "{wrong}");
        }
    }

    #[test]
    fn a_program_of_this_computer_is_only_loopback_with_its_port() {
        for right in ["http://localhost:11434", "http://127.0.0.1:1234", "https://[::1]:8080", "http://LOCALHOST:80"] {
            assert!(base(Provider::ThisComputer, right).is_ok_and(|base| base.ends_with(VERSION)), "{right}");
        }
        for wrong in
            ["http://localhost", "http://192.168.1.5:11434", "http://localhost.example:80", "http://localhost:0", "https://ai.example"]
        {
            assert_eq!(base(Provider::ThisComputer, wrong), Err(AddressFault::NotThisComputer), "{wrong}");
        }
    }

    #[test]
    fn a_key_is_never_written() {
        let key = Key::new("  sk-secret ");
        assert_eq!((key.expose(), format!("{key:?}")), ("sk-secret", "Key(…)".to_owned()));
        assert!(!format!("{:?}", (&key, Model::default())).contains("secret"));
    }

    #[test]
    fn a_model_is_complete_with_what_its_provider_needs() {
        let model = |provider, address: &str| Model { provider, address: address.into(), name: "m".into() };
        let (none, key) = (Key::default(), Key::new("k"));
        assert!(model(Provider::Anthropic, "").is_complete(&key) && !model(Provider::Anthropic, "").is_complete(&none));
        assert!(model(Provider::ThisComputer, "http://localhost:11434").is_complete(&none));
        assert!(model(Provider::Compatible, "https://ai.example").is_complete(&none), "some services ask for no key");
        assert!(!model(Provider::Compatible, "").is_complete(&key) && !Model::default().is_complete(&key));
    }
}
