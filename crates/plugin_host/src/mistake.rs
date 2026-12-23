use std::fmt;

use serde::{Deserialize, Serialize};

/// The file where `cargo plugin dev` leaves the mistakes of a plugin, beside its program, for the client to show them.
pub const MISTAKES: &str = "trouble.json";

/// What a mistake is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Matter {
    /// It does not build.
    #[default]
    Build,
    /// The files of `texts/`.
    Texts,
    /// The pages it asks for.
    Pages,
    /// What it uses and does not say.
    Permissions,
}

/// Something to fix in the code of a plugin, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mistake {
    pub message: String,
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub matter: Matter,
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}, line {}: {}", self.file, self.line, self.message)
    }
}
