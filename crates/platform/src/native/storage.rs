use std::path::Path;

use super::disk::{self, Change};

pub use super::disk::settle;

pub fn read(dir: Option<&Path>, name: &str) -> Option<String> {
    let path = dir?.join(name);
    settle();
    std::fs::read_to_string(path).ok()
}

pub fn save(dir: Option<&Path>, name: &str, text: String) {
    if let Some(dir) = dir {
        disk::later(dir.join(name), Change::Replace(text));
    }
}
