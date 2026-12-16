use ahash::AHashMap;
use rustbbo_assets::fetch::Http;
use rustbbo_room::materials::RoomMaterials;

use crate::engine::text::FontFace;
use serde::Deserialize;

pub const DEFAULT_CLIENT_ASSETS: &str = "https://images.habbo.com/habbo-clients/classic-js/prod/140_classic-js-017c98ab5911/generated";

#[derive(Deserialize)]
struct BundleEntry {
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct BundleIndex {
    entries: Vec<BundleEntry>,
}

pub struct Bundle {
    base: String,
    files: AHashMap<Box<str>, Box<str>>,
}

impl Bundle {
    pub fn load(http: &Http, root: &str, folder: &str) -> Result<Self, String> {
        let base = format!("{}/{folder}", root.trim_end_matches('/'));
        let index: BundleIndex =
            serde_json::from_str(&http.get_text(&format!("{base}/bundle.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let files = index.entries.into_iter().map(|e| (e.name.into_boxed_str(), e.file.into_boxed_str())).collect();
        Ok(Self { base, files })
    }

    pub fn url(&self, name: &str) -> Option<String> {
        self.files.get(name).map(|f| format!("{}/{f}", self.base))
    }

    pub fn text(&self, http: &Http, name: &str) -> Result<String, String> {
        let url = self.url(name).ok_or_else(|| format!("{name} missing from bundle"))?;
        http.get_text(&url).map_err(|e| e.to_string())
    }
}

pub struct ClientContent {
    pub room: Bundle,
    pub materials: RoomMaterials,
    pub fonts: Vec<(FontFace, bytes::Bytes)>,
}

impl ClientContent {
    pub fn load(http: &Http, root: &str) -> Result<Self, String> {
        let room = Bundle::load(http, root, "room-content")?;
        let materials = RoomMaterials::parse(&room.text(http, "room_visualization")?).map_err(|e| e.to_string())?;
        let ui = Bundle::load(http, root, "window-manager-com")?;
        let fonts = FontFace::ALL
            .iter()
            .filter_map(|&face| {
                let bytes = ui.url(face.asset()).and_then(|u| http.get(&u).ok());
                if bytes.is_none() {
                    log::warn!("font {} unavailable", face.asset());
                }
                Some((face, bytes?))
            })
            .collect();
        Ok(Self { room, materials, fonts })
    }
}
