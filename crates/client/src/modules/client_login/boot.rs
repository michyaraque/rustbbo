use std::iter;
use std::sync::Arc;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, bounded};
use platform::task;
use proto::protocol::Protocol;

use super::hotel::{environment, origin};
use crate::content::laps::Laps;
use crate::content::{Bundle, ClientContent, load_fonts};
use crate::engine::text::FontFace;
use crate::views::Library;

pub struct Booted {
    pub protocol: Protocol,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
}

pub const STEPS: [&str; 3] = ["fonts", "gamedata", "client assets"];

pub enum Progress {
    Step(&'static str),
    Fonts(Vec<(FontFace, text::Font)>),
}

pub struct Booting {
    pub result: Receiver<Result<Booted, String>>,
    pub progress: Receiver<Progress>,
}

pub fn start(http: Http, copy: String, client_assets: String, hotel: String, overrides: Vec<String>, views: Arc<Library>) -> Booting {
    let (tx, result) = bounded(1);
    let (step, progress) = crossbeam_channel::unbounded();
    task::spawn("boot", async move || {
        let report = |p: Progress| {
            let _ = step.send(p);
        };
        let _ = tx.send(boot(&http, &copy, &client_assets, &hotel, &overrides, &views, report).await);
    });
    Booting { result, progress }
}

const HOTEL: &str = "{hotel}";
const URL_PREFIX: &str = "url.prefix";
const LOCALIZATION_BUNDLE: &str = "localization-com";
const EMBEDDED_LOCALIZATIONS: [&str; 3] = ["default_localizations_en", "default_localizations", "development_localizations"];

async fn boot(
    http: &Http,
    copy: &str,
    client_assets: &str,
    hotel: &str,
    overrides: &[String],
    views: &Library,
    report: impl Fn(Progress) + Sync,
) -> Result<Booted, String> {
    let mut laps = Laps::start();
    report(Progress::Step(STEPS[0]));
    let fonts = async || {
        let fonts = load_fonts(http, client_assets).await?;
        report(Progress::Fonts(fonts));
        report(Progress::Step(STEPS[1]));
        Ok::<(), String>(())
    };
    let (fonts, gamedata) = task::both(fonts, async || load_gamedata(http, copy, client_assets, hotel, overrides).await).await;
    fonts?;
    let gamedata = gamedata?;
    laps.lap("fonts and gamedata");
    let protocol = Protocol::built_in();
    report(Progress::Step(STEPS[2]));
    let content = ClientContent::load(http, client_assets, &gamedata, views).await?;
    log::info!("protocol {} and gamedata ready", protocol.hello.release);
    Ok(Booted { protocol, gamedata: Arc::new(gamedata), content: Arc::new(content) })
}

async fn load_gamedata(http: &Http, copy: &str, client_assets: &str, hotel: &str, overrides: &[String]) -> Result<Gamedata, String> {
    let site = if copy.is_empty() { origin(hotel) } else { copy.trim_end_matches('/').replace(HOTEL, hotel) };
    let mut gamedata = Gamedata::load(http, &site).await.map_err(|e| e.to_string())?;
    gamedata.variables.set(URL_PREFIX, &origin(hotel));
    gamedata.variables.extend(&overrides.join("\n"));
    if !gamedata.variables.boolean("furni.descriptions.enabled") {
        gamedata.furnidata.clear_descriptions();
    }
    embedded_localizations(http, client_assets, environment(hotel), &mut gamedata).await;
    Ok(gamedata)
}

async fn embedded_localizations(http: &Http, client_assets: &str, environment: &str, gamedata: &mut Gamedata) {
    let bundle = match Bundle::load(http, client_assets, LOCALIZATION_BUNDLE).await {
        Ok(b) => b,
        Err(e) => return log::warn!("embedded localizations unavailable: {e}"),
    };
    let own = format!("default_localizations_{environment}");
    let others = EMBEDDED_LOCALIZATIONS.into_iter().filter(|name| *name != own);
    for name in iter::once(own.as_str()).chain(others) {
        match bundle.text(http, name).await {
            Ok(text) => gamedata.texts.fill_missing(&text),
            Err(e) => log::warn!("{name} unavailable: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_protocol_is_the_reference_release() {
        let protocol = Protocol::built_in();
        assert!(protocol.hello.release.starts_with(proto::protocol::BUILT_IN_RELEASE));
        assert!(protocol.composer_id("ClientHello").is_some());
    }
}
