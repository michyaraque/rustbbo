use crossbeam_channel::{Receiver, bounded};
use flate2::read::GzDecoder;
use platform::task;

const LIBRARIES: &[u8] = include_bytes!("libraries.json.gz");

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

fn packed() -> Result<Vec<License>, String> {
    let json = std::io::read_to_string(GzDecoder::new(LIBRARIES)).map_err(|e| e.to_string())?;
    parse(&json).map_err(|e| e.to_string())
}

pub fn load() -> Receiver<Result<Vec<License>, String>> {
    let (tx, rx) = bounded(1);
    task::spawn("licenses", async move || {
        if tx.send(packed()).is_err() {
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
    fn every_packed_library_has_a_title_and_a_text() {
        let licenses = packed().unwrap();
        assert!(licenses.iter().any(|license| license.title.starts_with("wgpu ")));
        assert!(licenses.iter().all(|license| !license.title.is_empty() && !license.text.is_empty()));
    }
}
