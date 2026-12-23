//! Which pages a plugin can ask for.

use crate::limits::LONGEST_ADDRESS;

/// How every address a plugin can ask for or open begins.
pub const SCHEME: &str = "https://";

/// The host of an address that can be asked for, or what is wrong with it.
///
/// # Errors
/// When a plugin can never ask for that address, whatever its hosts are.
pub fn host_of(address: &str) -> Result<&str, String> {
    if address.len() > LONGEST_ADDRESS {
        return Err(format!("the address has more than {LONGEST_ADDRESS} letters"));
    }
    let Some(rest) = address.strip_prefix(SCHEME) else {
        return Err(format!("the address has to start with {SCHEME}, and it is {address}"));
    };
    if !address.bytes().all(|b| b.is_ascii_graphic() && b != b'\\') {
        return Err("the address has a space or a letter that has to be written with %".to_owned());
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.contains(['@', ':']) {
        return Err(format!("{host} can only be the name of a host, without a user or a port"));
    }
    Ok(host)
}

/// Why a plugin that declares these hosts cannot ask for an address, and what to write.
pub fn refusal(address: &str, hosts: &[String]) -> Option<String> {
    let host = match host_of(address) {
        Ok(host) => host,
        Err(why) => return Some(why),
    };
    if hosts.iter().any(|allowed| allowed == host) {
        return None;
    }
    Some(if hosts.is_empty() {
        format!("write web = {{ hosts = [\"{host}\"] }} among the permissions of Cargo.toml")
    } else {
        format!("add \"{host}\" to the hosts of web in Cargo.toml")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_asked_says_what_to_write() {
        let hosts = ["example.com".to_owned()];
        assert_eq!(refusal("https://example.com/a?b=c#d", &hosts), None);
        let add = "add \"api.example.com\" to the hosts of web in Cargo.toml";
        assert_eq!(refusal("https://api.example.com/a", &hosts).as_deref(), Some(add));
        let write = "write web = { hosts = [\"example.com\"] } among the permissions of Cargo.toml";
        assert_eq!(refusal("https://example.com", &[]).as_deref(), Some(write));
        for address in ["http://example.com", "https://example.com:8080/", "https://example.com/ a", "file:///c/secret"] {
            assert!(host_of(address).is_err(), "{address}");
        }
    }
}
