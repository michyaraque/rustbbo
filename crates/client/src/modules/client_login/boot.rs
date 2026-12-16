use std::path::Path;
use std::sync::Arc;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, bounded};
use proto::crypto::{OsRandom, Random, hex_encode};
use proto::protocol::Protocol;
use serde_json::Value;

use super::hotel::code;
use crate::content::{ClientContent, load_fonts};
use crate::engine::text::FontFace;

pub struct Booted {
    pub protocol: Protocol,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
    pub fonts: Vec<(FontFace, text::Font)>,
}

pub fn start(http: Http, copy: String, client_assets: String, hotel: String) -> Receiver<Result<Booted, String>> {
    let (tx, rx) = bounded(1);
    std::thread::Builder::new()
        .name("boot".into())
        .spawn(move || {
            let _ = tx.send(boot(&http, &copy, &client_assets, &hotel));
        })
        .expect("spawn boot");
    rx
}

fn boot(http: &Http, copy: &str, client_assets: &str, hotel: &str) -> Result<Booted, String> {
    let copy = copy.trim_end_matches('/');
    let versions: Value =
        serde_json::from_str(&http.get_text(&format!("{copy}/versions.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let release = versions["hotels"][code(hotel)].as_str().ok_or("hotel missing from versions.json")?;
    let protocol = Protocol::from_json(&http.get_text(&format!("{copy}/protocols/{release}.json")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let gamedata = Gamedata::load(http, copy, code(hotel)).map_err(|e| e.to_string())?;
    let content = ClientContent::load(http, client_assets, &gamedata)?;
    let fonts = load_fonts(http, client_assets)?;
    log::info!("release {release}: protocol and gamedata ready");
    Ok(Booted { protocol, gamedata: Arc::new(gamedata), content: Arc::new(content), fonts })
}

pub fn identity(dir: Option<&Path>) -> (String, String) {
    let path = dir.map(|d| d.join("identity"));
    if let Some(text) = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
        let mut lines = text.lines();
        if let (Some(m), Some(f)) = (lines.next(), lines.next()) {
            return (m.to_string(), f.to_string());
        }
    }
    let mut raw = [0u8; 16];
    OsRandom.fill(&mut raw);
    let fingerprint = hex_encode(&raw);
    if let Some(p) = path {
        let _ = std::fs::write(p, format!("\n{fingerprint}\n"));
    }
    (String::new(), fingerprint)
}
