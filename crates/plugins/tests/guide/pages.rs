use std::path::{Path, PathBuf};

pub const FENCE: &str = "```";
const FRONT: &str = "docs/plugins.md";
const CHAPTERS: &str = "docs/plugins";
const REFERENCE: &str = "docs/plugins/reference";

/// A page of the documentation, by its path from the root of the repository.
pub struct Page {
    pub path: String,
    pub text: String,
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: String) -> Page {
    let text = std::fs::read_to_string(root().join(&path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Page { path, text: text.replace("\r\n", "\n") }
}

fn inside(folder: &str) -> Vec<Page> {
    let entries = root().join(folder).read_dir().unwrap_or_else(|e| panic!("{folder}: {e}"));
    let names = entries.flatten().filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<String> = names.filter(|name| name.ends_with(".md")).collect();
    names.sort();
    names.iter().map(|name| read(format!("{folder}/{name}"))).collect()
}

/// What a person writes: the front page and the chapters.
pub fn written() -> Vec<Page> {
    std::iter::once(read(FRONT.to_owned())).chain(inside(CHAPTERS)).collect()
}

/// Every page, the generated ones too.
pub fn all() -> Vec<Page> {
    written().into_iter().chain(inside(REFERENCE)).collect()
}
