use serde::{Deserialize, Serialize};

/// A plugin that is in the shop of plugins of the client.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginOffer {
    /// Its identifier in the shop.
    pub id: String,
    /// Its name in the language of the client.
    pub name: String,
    /// What it does, in the language of the client.
    pub description: String,
    /// Who made it.
    pub authors: Vec<String>,
    /// The newest version in the shop.
    pub version: String,
    /// Its category, when it has one.
    pub category: Option<String>,
    /// Whether it is already installed in this client.
    pub installed: bool,
}

/// What the shop of plugins has for a search.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSearch {
    /// Whether the list of plugins has arrived and can be searched.
    pub ready: bool,
    /// The plugins that match, the best first. It is empty until it is ready.
    pub offers: Vec<PluginOffer>,
}

/// The shop of plugins of the client.
#[plugin_macros::calls(Plugins)]
pub trait PluginsHost {
    /// Searches the plugins of the shop by words in their name, description or author. An empty text gives the first ones, 20 at most.
    fn search(&mut self, words: &str) -> PluginSearch;

    /// The plugins installed in this client, with their name and what they do. Empty until the list of plugins has arrived.
    fn installed(&mut self) -> Vec<PluginOffer>;
}
