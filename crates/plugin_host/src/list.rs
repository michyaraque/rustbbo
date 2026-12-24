use serde::{Deserialize, Serialize};

use crate::about::About;
use crate::package::PICTURES;

pub const LIST: &str = "index.json";
pub const LIST_FORMAT: u32 = 1;
const COMMIT: usize = 40;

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

pub fn picture_path(commit: &str, id: &str, name: &str) -> String {
    format!("{commit}/plugins/{id}/{PICTURES}{name}")
}

pub fn is_picture_of(path: &str, id: &str) -> bool {
    let Some((commit, rest)) = path.split_once('/') else { return false };
    let is_commit = commit.len() == COMMIT && commit.bytes().all(|letter| letter.is_ascii_hexdigit());
    let name = rest.strip_prefix(&format!("plugins/{id}/{PICTURES}"));
    is_commit && name.is_some_and(is_picture_name)
}

pub fn is_picture_name(name: &str) -> bool {
    let plain = |letter: u8| letter.is_ascii_alphanumeric() || matches!(letter, b'-' | b'_');
    name.strip_suffix(".png").is_some_and(|stem| !stem.is_empty() && stem.bytes().all(plain))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_only_taken_from_the_folder_of_its_plugin() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        assert!(is_picture_of(&picture_path(commit, "night-light", "1-window.png"), "night-light"));
        let bad = [
            picture_path(commit, "bell", "1.png"),
            picture_path("main", "night-light", "1.png"),
            picture_path(commit, "night-light", "../../up.png"),
            picture_path(commit, "night-light", "a.svg"),
            picture_path(commit, "night-light", ".png"),
            picture_path(commit, "night-light", "a.png?b.png"),
            "night-light.1.png".into(),
        ];
        assert!(bad.iter().all(|path| !is_picture_of(path, "night-light")), "{bad:?}");
    }
}
