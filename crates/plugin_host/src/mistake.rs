use std::fmt;

use serde::{Deserialize, Serialize};

pub const MISTAKES: &str = "trouble.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Matter {
    #[default]
    Build,
    Texts,
    Pages,
    Permissions,
}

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
