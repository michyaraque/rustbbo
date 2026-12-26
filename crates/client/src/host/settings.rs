use std::collections::VecDeque;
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
    pub stats_top: f32,
    pub rhythm: bool,
    pub cache_dir: Option<PathBuf>,
    pub plugins_dir: Option<PathBuf>,
    pub writes_plugins: bool,
    pub follows_terminal: bool,
    pub handed_plugin: Option<PathBuf>,
    pub shown_view: Option<String>,
    pub shown_tabs: VecDeque<String>,
    pub stops_at_trouble: bool,
    pub backend: Option<GraphicsApi>,
}
