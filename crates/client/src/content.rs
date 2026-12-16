use ahash::AHashMap;
use assets::fetch::Http;
use assets::gamedata::Gamedata;
use avatar::animation::Animations;
use avatar::figure::{FigureData, FigureMap};
use room::materials::RoomMaterials;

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

pub struct AvatarContent {
    pub figure: FigureData,
    pub map: FigureMap,
    pub animations: Animations,
}

impl AvatarContent {
    pub fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let figure_url = gamedata.figure_data_url().ok_or("gamedata has no figurepartlist_json")?;
        let figure = FigureData::parse_json(&http.get_text(figure_url).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let map_url = gamedata.figure_map_url().ok_or("no figure map url")?;
        let map = FigureMap::parse(&http.get_text(&map_url).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let lib = Bundle::load(http, root, "avatar-render-lib")?;
        let animations = Animations::parse(&lib.text(http, "HabboAvatarAnimation")?).map_err(|e| e.to_string())?;
        log::info!("avatar data: {} sets, {} figure libraries", figure.set_count(), map.len());
        Ok(Self { figure, map, animations })
    }
}

pub struct ClientContent {
    pub room: Bundle,
    pub materials: RoomMaterials,
    pub fonts: Vec<(FontFace, bytes::Bytes)>,
    pub avatar: AvatarContent,
}

impl ClientContent {
    pub fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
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
        let avatar = AvatarContent::load(http, root, gamedata)?;
        Ok(Self { room, materials, fonts, avatar })
    }
}
