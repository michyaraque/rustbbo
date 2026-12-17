use std::sync::Arc;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, bounded};
use proto::protocol::{BUILT_IN_RELEASE, Protocol};
use serde_json::Value;

use super::hotel::{code, origin};
use crate::content::{Bundle, ClientContent, load_fonts};
use crate::engine::text::FontFace;

pub struct Booted {
    pub protocol: Protocol,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
}

pub const STEPS: [&str; 5] = ["fonts", "versions.json", "protocol", "gamedata", "client assets"];

pub enum Progress {
    Step(&'static str),
    Fonts(Vec<(FontFace, text::Font)>),
}

pub struct Booting {
    pub result: Receiver<Result<Booted, String>>,
    pub progress: Receiver<Progress>,
}

pub fn start(http: Http, copy: String, client_assets: String, hotel: String, overrides: Vec<String>) -> Booting {
    let (tx, result) = bounded(1);
    let (step, progress) = crossbeam_channel::unbounded();
    std::thread::Builder::new()
        .name("boot".into())
        .spawn(move || {
            let report = |p: Progress| {
                let _ = step.send(p);
            };
            let _ = tx.send(boot(&http, &copy, &client_assets, &hotel, &overrides, report));
        })
        .expect("spawn boot");
    Booting { result, progress }
}

const URL_PREFIX: &str = "url.prefix";
const LOCALIZATION_BUNDLE: &str = "localization-com";
const EMBEDDED_LOCALIZATIONS: [&str; 2] = ["default_localizations", "development_localizations"];

fn published(versions: &Value, release: &str) -> bool {
    versions["protocols"].as_array().is_some_and(|list| list.iter().any(|p| p.as_str() == Some(release) || p.as_u64().is_some_and(|n| n.to_string() == release)))
}

fn protocol_for(http: &Http, copy: &str, release: &str, versions: &Value) -> Protocol {
    if release.is_empty() || release == BUILT_IN_RELEASE || !published(versions, release) {
        return Protocol::built_in();
    }
    let fetched = http.get_text(&format!("{copy}/protocols/{release}.json")).map_err(|e| e.to_string());
    match fetched.and_then(|text| Protocol::from_json(&text).map_err(|e| e.to_string())) {
        Ok(protocol) => protocol,
        Err(e) => {
            log::warn!("the protocol of {release} could not be used, so the built-in one is used: {e}");
            Protocol::built_in()
        }
    }
}

fn boot(
    http: &Http,
    copy: &str,
    client_assets: &str,
    hotel: &str,
    overrides: &[String],
    report: impl Fn(Progress),
) -> Result<Booted, String> {
    let copy = copy.trim_end_matches('/');
    report(Progress::Step(STEPS[0]));
    report(Progress::Fonts(load_fonts(http, client_assets)?));
    report(Progress::Step(STEPS[1]));
    let versions: Value =
        serde_json::from_str(&http.get_text(&format!("{copy}/versions.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let release = versions["hotels"][code(hotel)].as_str().ok_or("hotel missing from versions.json")?;
    report(Progress::Step(STEPS[2]));
    let protocol = protocol_for(http, copy, release, &versions);
    report(Progress::Step(STEPS[3]));
    let mut gamedata = Gamedata::load(http, copy, code(hotel)).map_err(|e| e.to_string())?;
    gamedata.variables.set(URL_PREFIX, &origin(hotel));
    gamedata.variables.extend(&overrides.join("\n"));
    embedded_localizations(http, client_assets, &mut gamedata);
    report(Progress::Step(STEPS[4]));
    let content = ClientContent::load(http, client_assets, &gamedata)?;
    log::info!("release {release}: protocol and gamedata ready");
    Ok(Booted { protocol, gamedata: Arc::new(gamedata), content: Arc::new(content) })
}

fn embedded_localizations(http: &Http, client_assets: &str, gamedata: &mut Gamedata) {
    let bundle = match Bundle::load(http, client_assets, LOCALIZATION_BUNDLE) {
        Ok(b) => b,
        Err(e) => return log::warn!("embedded localizations unavailable: {e}"),
    };
    for name in EMBEDDED_LOCALIZATIONS {
        match bundle.text(http, name) {
            Ok(text) => gamedata.texts.fill_missing(&text),
            Err(e) => log::warn!("{name} unavailable: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_releases_with_a_published_protocol_are_fetched() {
        let versions: Value = serde_json::from_str(r#"{"hotels":{"com":"140"},"protocols":["134","137"]}"#).unwrap();
        assert!(published(&versions, "137"));
        assert!(!published(&versions, "140"));
        assert!(!published(&serde_json::json!({}), "137"));
    }

    #[test]
    fn the_built_in_protocol_is_the_reference_release() {
        let protocol = Protocol::built_in();
        assert!(protocol.hello.release.starts_with(BUILT_IN_RELEASE));
        assert!(protocol.composer_id("ClientHello").is_some());
    }
}
