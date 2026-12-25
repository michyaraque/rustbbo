use std::fmt;
use std::io;
use std::str::FromStr;

pub use crate::imp::update::{Installation, Transfer, unpack};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a version made of three numbers")]
pub struct ParseVersionError;

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }
}

impl FromStr for Version {
    type Err = ParseVersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.split('.').map(|part| {
            let is_number = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            part.parse().ok().filter(|_| is_number).ok_or(ParseVersionError)
        });
        let mut next = || parts.next().unwrap_or(Err(ParseVersionError));
        let version = Self::new(next()?, next()?, next()?);
        if parts.next().is_some() { Err(ParseVersionError) } else { Ok(version) }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Hosts(&'static [&'static str]),
    Loopback,
}

const LOOPBACK: &str = "127.0.0.1";

impl Reach {
    pub fn allows(self, url: &str) -> bool {
        let (scheme, rest) = url.split_once("://").unwrap_or_default();
        let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
        match self {
            Self::Hosts(hosts) => scheme == "https" && hosts.contains(&authority),
            Self::Loopback => {
                scheme == "http" && authority.split_once(':').is_some_and(|(host, port)| host == LOOPBACK && port.parse::<u16>().is_ok())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Continue,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransferError {
    #[error("the address is not one of the allowed ones")]
    Forbidden,
    #[error("too many redirections")]
    Redirects,
    #[error("larger than the {limit} bytes allowed")]
    TooLarge { limit: usize },
    #[error("cancelled")]
    Cancelled,
    #[error("http status {0}")]
    Status(u16),
    #[error("{0}")]
    Transport(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Zip,
    TarGz,
}

#[derive(Debug, thiserror::Error)]
pub enum UnpackError {
    #[error("the package has no {0}")]
    Missing(String),
    #[error("the executable is larger than allowed")]
    TooLarge,
    #[error("the package cannot be read: {0}")]
    Unreadable(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trial {
    Untried,
    Started,
    Passed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    pub version: Version,
    pub previous: Version,
    pub trial: Trial,
}

impl Record {
    pub fn encode(&self) -> String {
        let trial = match self.trial {
            Trial::Untried => "untried",
            Trial::Started => "started",
            Trial::Passed => "passed",
        };
        format!("version={}\nprevious={}\ntrial={trial}\n", self.version, self.previous)
    }

    pub fn decode(text: &str) -> Option<Self> {
        let value = |key: &str| text.lines().filter_map(|line| line.split_once('=')).find_map(|(k, v)| (k == key).then_some(v));
        let trial = match value("trial")? {
            "untried" => Trial::Untried,
            "started" => Trial::Started,
            "passed" => Trial::Passed,
            _ => return None,
        };
        Some(Self { version: value("version")?.parse().ok()?, previous: value("previous")?.parse().ok()?, trial })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Previous,
    Nothing,
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the folder of the client is not writable: {0}")]
    ReadOnly(io::Error),
    #[error("another copy of the client is installing an update")]
    Busy,
    #[error("the installed client is not the running one any more")]
    AlreadyReplaced,
    #[error("the executable is not the expected version")]
    Unusable,
    #[error("something does not let the executable start: {0}")]
    Blocked(io::Error),
    #[error("there is no previous version")]
    NothingKept,
    #[error("{0}")]
    Files(#[from] io::Error),
    #[error("the client could not be put back, it was left in {left_in}: {error}")]
    NotRestored { left_in: String, error: io::Error },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_three_numbers_in_order() {
        let version = |text: &str| text.parse::<Version>();
        assert!(version("0.10.0").is_ok_and(|v| v > Version::new(0, 9, 12)));
        assert_eq!(version("1.2.3").map(|v| v.to_string()), Ok("1.2.3".into()));
        for wrong in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "1.+2.3", "v1.2.3", "1.2.99999999999", " 1.2.3"] {
            assert_eq!(version(wrong), Err(ParseVersionError), "{wrong}");
        }
    }

    #[test]
    fn only_the_exact_hosts_over_https_are_reachable() {
        let reach = Reach::Hosts(&["files.example.test"]);
        assert!(reach.allows("https://files.example.test/a/b?c=d"));
        for wrong in [
            "http://files.example.test/a",
            "https://files.example.test.evil.test/a",
            "https://files.example.test@evil.test/a",
            "https://user@files.example.test/a",
            "https://evil.test/files.example.test",
            "https://evil.test\\files.example.test/",
            "https://files.example.test:8443/a",
            "https://FILES.example.test/a",
            "http://127.0.0.1:80/a",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!reach.allows(wrong), "{wrong}");
        }
    }

    #[test]
    fn a_test_server_is_only_ever_the_own_machine() {
        assert!(Reach::Loopback.allows("http://127.0.0.1:8080/latest"));
        for wrong in [
            "https://example.test/",
            "http://127.0.0.1.evil.test:80/",
            "http://127.0.0.1@evil.test:80/",
            "http://localhost:80/",
            "http://127.0.0.1/",
        ] {
            assert!(!Reach::Loopback.allows(wrong), "{wrong}");
        }
    }

    #[test]
    fn the_record_survives_a_round_trip_and_ignores_damage() {
        for trial in [Trial::Untried, Trial::Started, Trial::Passed] {
            let record = Record { version: Version::new(1, 3, 0), previous: Version::new(1, 2, 9), trial };
            assert_eq!(Record::decode(&record.encode()), Some(record));
        }
        assert_eq!(Record::decode(""), None);
        assert_eq!(Record::decode("version=1.3.0\nprevious=1.2"), None);
    }
}
