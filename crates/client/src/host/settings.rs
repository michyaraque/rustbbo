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
    pub rhythm: bool,
    pub cache_dir: Option<PathBuf>,
    pub plugins_dir: Option<PathBuf>,
    pub writes_plugins: bool,
    pub follows_terminal: bool,
    /// The file of a plugin the client was opened with.
    pub handed_plugin: Option<PathBuf>,
    pub shown_view: Option<String>,
    /// The tabs to open in the window of a plugin, one inside another.
    pub shown_tabs: VecDeque<String>,
    /// Whether the client closes when a plugin breaks or something it is asked for does not exist.
    pub stops_at_trouble: bool,
    pub backend: Option<GraphicsApi>,
}
