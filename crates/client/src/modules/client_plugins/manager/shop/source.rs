use platform::update::Reach;

use crate::releases::OFFICIAL;

pub const CATALOGUE_PUBLIC_KEY: &str = "RWRvvxfxix2vj+H/Xn5CVRp5ZHx9L+oofhl9Kage/gGkiAkfYdDoSb3i";
pub const LARGEST_LIST: usize = 4 << 20;

const FILES: &str = "https://github.com/michyaraque/rustbbo-plugins/releases/download/catalogue-";
const CODE: &str = "https://raw.githubusercontent.com/michyaraque/rustbbo-plugins";
const CODE_HOSTS: [&str; 1] = ["raw.githubusercontent.com"];
const TEST_SOURCE: &str = "client.plugins.url=";
const TEST_KEY: &str = "client.plugins.key=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Official,
    Tests,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub origin: Origin,
    pub key: String,
    pub reach: Reach,
    pub picture_reach: Reach,
    files: String,
    code: String,
}

impl Source {
    pub fn of_arguments(variables: &[String]) -> Self {
        let given = |name: &str| variables.iter().find_map(|line| line.strip_prefix(name));
        match given(TEST_SOURCE).filter(|url| Reach::Loopback.allows(url)) {
            Some(url) => Self {
                origin: Origin::Tests,
                key: given(TEST_KEY).unwrap_or_default().into(),
                reach: Reach::Loopback,
                picture_reach: Reach::Loopback,
                files: url.trim_end_matches('/').into(),
                code: url.trim_end_matches('/').into(),
            },
            None => Self {
                origin: Origin::Official,
                key: CATALOGUE_PUBLIC_KEY.into(),
                reach: OFFICIAL,
                picture_reach: Reach::Hosts(&CODE_HOSTS),
                files: format!("{FILES}{}", plugins::API),
                code: CODE.into(),
            },
        }
    }

    pub fn is_open(&self) -> bool {
        !self.key.is_empty()
    }

    pub fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.files)
    }

    pub fn picture(&self, path: &str) -> String {
        format!("{}/{path}", self.code)
    }
}

#[cfg(test)]
mod tests {
    use plugin_host::LIST;

    use super::*;

    #[test]
    fn the_official_address_is_allowed_and_its_key_is_a_valid_one_when_there_is_one() {
        let source = Source::of_arguments(&["client.plugins.key=other".into()]);
        assert_eq!((source.origin, source.key.as_str()), (Origin::Official, CATALOGUE_PUBLIC_KEY));
        assert!(source.reach.allows(&source.file(LIST)));
        assert!(source.picture_reach.allows(&source.picture("a.png")) && !source.reach.allows(&source.picture("a.png")));
        assert!(CATALOGUE_PUBLIC_KEY.is_empty() || minisign_verify::PublicKey::from_base64(CATALOGUE_PUBLIC_KEY).is_ok());
    }

    #[test]
    fn an_argument_only_leads_to_the_own_machine() {
        let chosen = |url: &str| Source::of_arguments(&[format!("client.plugins.url={url}"), "client.plugins.key=k".into()]);
        let local = chosen("http://127.0.0.1:8080/");
        assert_eq!(
            (local.origin, local.key.as_str(), local.file("a.plugin")),
            (Origin::Tests, "k", "http://127.0.0.1:8080/a.plugin".into())
        );
        for other in ["https://example.test", "http://example.test:80", ""] {
            assert_eq!(chosen(other).origin, Origin::Official, "{other}");
        }
    }
}
