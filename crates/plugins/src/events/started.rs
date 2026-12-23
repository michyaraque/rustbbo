use serde::{Deserialize, Serialize};

/// The plugin has just started: the client was opened, or the plugin was turned on or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Started {
    /// Whether it had never saved its settings.
    pub is_first: bool,
}

/// The settings of the plugin are ready, or one of them has just changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsChanged {}
