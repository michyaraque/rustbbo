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

/// What one control of a window or a panel is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginParameter {
    /// How the method of the plugin calls it.
    pub name: String,
    /// What it can be, such as a furni of the room or a whole number.
    pub kind: String,
    /// Whether it can be left out.
    pub is_optional: bool,
}

/// Where an action of another plugin appears.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPlace {
    /// A command, a menu, a window or a panel: `command`, `menu`, `window` or `panel`.
    pub kind: String,
    /// The command as it is written after the colon, the title of the window or the label of the menu or the panel.
    pub name: String,
    /// What a menu or a panel belongs to, such as `furni` or `user`.
    pub target: Option<String>,
}

/// One thing an installed plugin can do, with its places and parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginAction {
    /// The identifier of the plugin that owns it.
    pub plugin: String,
    /// The name of that plugin in the language of the client.
    pub plugin_name: String,
    /// The name of its method.
    pub action: String,
    /// What it does, in the language of the client.
    pub help: String,
    /// Its commands, menu entries, windows and panels.
    pub places: Vec<PluginPlace>,
    /// What its method receives, in order.
    pub parameters: Vec<PluginParameter>,
}

/// What the other plugins of the client have for a search.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSearch {
    /// Whether the shop list has arrived.
    pub ready: bool,
    /// What the installed plugins can do that matches the words.
    pub actions: Vec<PluginAction>,
    /// The plugins of the shop that match the words, with whether they are installed.
    pub offers: Vec<PluginOffer>,
}

/// What running, reading or touching something in another plugin has answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginAnswer {
    /// It is not finished yet, and this says what it waits for.
    Waiting(String),
    /// It finished, and this is what the plugin showed or notified.
    Done(String),
    /// It did not run or failed, and this says why.
    Wrong(String),
}

/// The other plugins of the client.
#[plugin_macros::calls(Plugins)]
pub trait PluginsHost {
    /// Finds what installed plugins can do, from their commands, menus, windows and panels, and the plugins of the shop that match. An empty text gives the first ones.
    #[needs(Plugins)]
    fn search(&mut self, words: &str) -> PluginSearch;

    /// Runs a command or a menu entry of another installed plugin with its parameters, and gives what it shows or notifies. It needs `Ai.automate`.
    #[needs(Plugins)]
    fn run(&mut self, plugin: &str, action: &str, words: &str) -> PluginAnswer;

    /// Reads a window or a panel of another installed plugin as text, with a number for each control. It needs the permission `plugins`.
    #[needs(Plugins)]
    fn read(&mut self, plugin: &str, action: &str, given: &str) -> PluginAnswer;

    /// Presses, writes or chooses in one of the controls of a window or a panel of another installed plugin, and gives it again as text. It needs `Ai.automate`.
    #[needs(Plugins)]
    fn touch(&mut self, plugin: &str, action: &str, given: &str, control: u32, change: &str) -> PluginAnswer;
}
