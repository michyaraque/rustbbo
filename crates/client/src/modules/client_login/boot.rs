use std::sync::Arc;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, bounded};
use proto::protocol::Protocol;
use serde_json::Value;

use super::hotel::{code, origin};
use crate::content::{ClientContent, load_fonts};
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
    let protocol = Protocol::from_json(&http.get_text(&format!("{copy}/protocols/{release}.json")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    report(Progress::Step(STEPS[3]));
    let mut gamedata = Gamedata::load(http, copy, code(hotel)).map_err(|e| e.to_string())?;
    gamedata.variables.set(URL_PREFIX, &origin(hotel));
    gamedata.variables.extend(&overrides.join("\n"));
    report(Progress::Step(STEPS[4]));
    let content = ClientContent::load(http, client_assets, &gamedata)?;
    log::info!("release {release}: protocol and gamedata ready");
    Ok(Booted { protocol, gamedata: Arc::new(gamedata), content: Arc::new(content) })
}
