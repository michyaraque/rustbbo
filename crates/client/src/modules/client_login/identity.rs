use std::path::{Path, PathBuf};

use proto::crypto::{OsRandom, Random, hex_encode};

const FILE: &str = "identity";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub machine_id: String,
    pub fingerprint: String,
}

fn path(dir: Option<&Path>) -> Option<PathBuf> {
    dir.map(|d| d.join(FILE))
}

fn parse(text: &str) -> Option<Identity> {
    let mut lines = text.lines();
    let (machine_id, fingerprint) = (lines.next()?, lines.next()?);
    (!fingerprint.is_empty()).then(|| Identity { machine_id: machine_id.to_string(), fingerprint: fingerprint.to_string() })
}

fn store(dir: Option<&Path>, identity: &Identity) {
    if let Some(p) = path(dir) {
        let _ = std::fs::write(p, format!("{}\n{}\n", identity.machine_id, identity.fingerprint));
    }
}

pub fn load(dir: Option<&Path>) -> Identity {
    if let Some(identity) = path(dir).and_then(|p| std::fs::read_to_string(p).ok()).as_deref().and_then(parse) {
        return identity;
    }
    let mut raw = [0u8; 16];
    OsRandom.fill(&mut raw);
    let identity = Identity { machine_id: String::new(), fingerprint: hex_encode(&raw) };
    store(dir, &identity);
    identity
}

pub fn remember_machine_id(dir: Option<&Path>, machine_id: &str) {
    let mut identity = load(dir);
    if identity.machine_id != machine_id {
        identity.machine_id = machine_id.to_string();
        store(dir, &identity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_id_is_kept_for_the_next_login() {
        let dir = std::env::temp_dir().join(format!("identity-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = load(Some(&dir));
        assert!(first.machine_id.is_empty() && first.fingerprint.len() == 32);
        remember_machine_id(Some(&dir), "~abc");
        assert_eq!(load(Some(&dir)), Identity { machine_id: "~abc".into(), fingerprint: first.fingerprint });
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(parse("\n"), None);
    }
}
