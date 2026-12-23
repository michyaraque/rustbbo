//! The list of the shop, as it is published and as the client reads it.

use serde::{Deserialize, Serialize};

use crate::about::About;

/// The file with the list, beside the plugins.
pub const LIST: &str = "index.json";
/// Changes when a client cannot read the list any more.
pub const LIST_FORMAT: u32 = 1;

/// The whole list. Its plugins are read one by one, so that one that is wrong does not take the others away.
#[derive(Debug, Serialize, Deserialize)]
pub struct Index<P> {
    pub format: u32,
    pub plugins: Vec<P>,
}

/// A picture of the shop, which is a file beside the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedPicture {
    pub file: String,
    pub size: usize,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

/// A plugin of the list: what a player sees before downloading it, and how to know it is that one.
#[derive(Debug, Serialize, Deserialize)]
pub struct Listed {
    /// With the permissions it declares, which are the ones its program uses.
    #[serde(flatten)]
    pub about: About,
    pub api: u32,
    #[serde(default)]
    pub additions: u32,
    pub file: String,
    pub size: usize,
    pub sha256: String,
    /// The day this version was published.
    #[serde(default)]
    pub published: Option<String>,
    /// The bytes of its icon, for the list. One that is too large is only seen once it is installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<ListedPicture>,
}

/// The name of a picture of the shop, beside the package it is of. The first one is 1.
pub fn picture_name(id: &str, number: usize) -> String {
    format!("{id}.{number}.png")
}
