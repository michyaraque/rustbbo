use serde::{Deserialize, Serialize};

use crate::about::About;

pub const LIST: &str = "index.json";
pub const LIST_FORMAT: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub struct Index<P> {
    pub format: u32,
    pub plugins: Vec<P>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedPicture {
    pub file: String,
    pub size: usize,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Listed {
    #[serde(flatten)]
    pub about: About,
    pub api: u32,
    #[serde(default)]
    pub additions: u32,
    pub file: String,
    pub size: usize,
    pub sha256: String,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<ListedPicture>,
}

pub fn picture_name(id: &str, number: usize) -> String {
    format!("{id}.{number}.png")
}
