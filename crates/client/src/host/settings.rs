use std::path::PathBuf;

use crate::engine::options::GraphicsApi;

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub ticket: Option<String>,
    pub hotel: Option<String>,
    pub fingerprint: Option<String>,
    pub variables: Vec<String>,
    pub gamedata: String,
    pub client_assets: String,
    pub demo: bool,
    pub ask_ticket: bool,
    pub stats: bool,
    pub rhythm: bool,
    pub cache_dir: Option<PathBuf>,
    pub backend: Option<GraphicsApi>,
}
