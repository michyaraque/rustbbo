use assets::fetch::Http;
use crossbeam_channel::{Receiver, bounded};
use platform::task;

const FILE: &str = "third-party-licenses.json";
const BUNDLES: &str = "/generated";

type Entry = (String, String, String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    pub title: String,
    pub text: String,
}

pub fn parse(json: &str) -> Result<Vec<License>, serde_json::Error> {
    let entries: Vec<Entry> = serde_json::from_str(json)?;
    Ok(entries.into_iter().map(|(name, version, kind, text)| License { title: format!("{name} {version} - {kind}"), text }).collect())
}

fn address(client_assets: &str) -> String {
    let root = client_assets.trim_end_matches('/');
    let release = root.strip_suffix(BUNDLES).unwrap_or(root);
    let scheme = if release.starts_with("http") { "" } else { "file://" };
    format!("{scheme}{release}/{FILE}")
}

pub fn load(http: Http, client_assets: &str) -> Receiver<Result<Vec<License>, String>> {
    let (tx, rx) = bounded(1);
    let address = address(client_assets);
    task::spawn("licenses", async move || {
        let loaded = match http.get_text(&address).await {
            Ok(json) => parse(&json).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        if tx.send(loaded).is_err() {
            log::debug!("licenses: the window closed before they arrived");
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_four_texts() {
        let licenses = parse(r#"[["lamp","1.2.0","MIT","Free to use"],["sofa","3.0.1","ISC","Also free"]]"#).unwrap();
        assert_eq!(licenses[0], License { title: "lamp 1.2.0 - MIT".into(), text: "Free to use".into() });
        assert_eq!(licenses.len(), 2);
        assert!(parse(r#"[["lamp","1.2.0","MIT"]]"#).is_err());
        assert!(parse(r#"{"lamp":"MIT"}"#).is_err());
    }

    #[test]
    fn the_list_sits_beside_the_bundles_of_the_release() {
        assert_eq!(address("https://site.test/7/generated"), "https://site.test/7/third-party-licenses.json");
        assert_eq!(address("D:/client/"), "file://D:/client/third-party-licenses.json");
    }
}
