use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use plugin_host::{EXTENSION, PROGRAM, Package, PackageError};
use ui::skin::Rect;

use super::kept::storage;

const SETTINGS: &str = "settings.json";
const WINDOWS: &str = "windows.json";
const DATA: &str = "data";

#[derive(Default)]
pub struct Watched {
    seen: BTreeMap<PathBuf, SystemTime>,
}

pub struct Change {
    pub path: PathBuf,
    pub package: Option<Result<Package, PackageError>>,
}

fn changed_at(path: &Path) -> Option<SystemTime> {
    let program = if path.is_dir() {
        path.join(PROGRAM)
    } else {
        path.extension().filter(|extension| *extension == EXTENSION)?;
        path.to_owned()
    };
    program.metadata().and_then(|data| data.modified()).ok()
}

fn read(path: &Path) -> Result<Package, PackageError> {
    if path.is_dir() { Package::from_folder(path) } else { Package::from_bytes(&Package::bytes_of(path)?) }
}

impl Watched {
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.seen.keys().map(PathBuf::as_path)
    }

    /// Reads a file again the next time, as if it were new.
    pub fn forget(&mut self, path: &Path) {
        self.seen.remove(path);
    }

    pub fn changes(&mut self, folder: &Path) -> Vec<Change> {
        let entries = folder.read_dir().into_iter().flatten().flatten().map(|entry| entry.path());
        let found: BTreeMap<PathBuf, SystemTime> = entries.filter_map(|path| changed_at(&path).map(|at| (path, at))).collect();
        if found == self.seen {
            return Vec::new();
        }
        let gone = self.seen.keys().filter(|path| !found.contains_key(*path)).map(|path| Change { path: path.clone(), package: None });
        let new = found.iter().filter(|(path, at)| self.seen.get(*path) != Some(at));
        let changes = gone.chain(new.map(|(path, _)| Change { path: path.clone(), package: Some(read(path)) })).collect();
        self.seen = found;
        changes
    }
}

fn beside(path: &Path, file: &str) -> PathBuf {
    if path.is_dir() { path.join(file) } else { path.with_extension(file) }
}

/// What a plugin has saved: its settings, where the player left its windows and its own files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub settings: Option<String>,
    pub windows: BTreeMap<String, Rect>,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Saved {
    pub fn read(path: &Path) -> Self {
        let windows = std::fs::read(beside(path, WINDOWS)).unwrap_or_default();
        let windows: BTreeMap<String, [i32; 4]> = serde_json::from_slice(&windows).unwrap_or_default();
        Self {
            settings: std::fs::read_to_string(settings(path)).ok(),
            windows: windows.into_iter().map(|(name, [x, y, w, h])| (name, Rect::new(x, y, w, h))).collect(),
            files: storage::read(&data_folder(path)),
        }
    }
}

pub fn settings(path: &Path) -> PathBuf {
    beside(path, SETTINGS)
}

/// The file that remembers the windows of a plugin, by the name of their method, and what it says.
pub fn windows(path: &Path, windows: &BTreeMap<String, Rect>) -> (PathBuf, Vec<u8>) {
    let places: BTreeMap<&String, [i32; 4]> = windows.iter().map(|(name, at)| (name, [at.x, at.y, at.w, at.h])).collect();
    (beside(path, WINDOWS), serde_json::to_vec(&places).unwrap_or_default())
}

pub fn data_folder(path: &Path) -> PathBuf {
    beside(path, DATA)
}

/// Where a plugin goes when it is installed.
pub fn packed(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

/// Deletes the file of a plugin and everything it had saved beside it.
pub fn delete(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)?;
    let gone = |result: std::io::Result<()>| result.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    for file in [SETTINGS, WINDOWS] {
        gone(std::fs::remove_file(beside(path, file)))?;
    }
    gone(std::fs::remove_dir_all(data_folder(path)))
}

/// The bytes of the settings and the files a plugin has saved.
pub fn saved_size(path: &Path) -> u64 {
    let files = data_folder(path).read_dir().into_iter().flatten().flatten().map(|entry| entry.path());
    files
        .chain([beside(path, SETTINGS), beside(path, WINDOWS)])
        .filter_map(|file| file.metadata().ok())
        .filter(|file| file.is_file())
        .map(|file| file.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_a_removed_plugin_is_left_and_the_others_stay() {
        let folder = std::env::temp_dir().join(format!("plugin-store-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (path, other) = (packed(&folder, "night-light"), packed(&folder, "night"));
        for path in [&path, &other] {
            std::fs::write(path, "x").expect("a file");
            std::fs::write(settings(path), "{}").expect("its settings");
            let (file, text) = windows(path, &BTreeMap::new());
            std::fs::write(file, text).expect("where its windows were");
            std::fs::create_dir_all(data_folder(path)).expect("a folder for its files");
            std::fs::write(data_folder(path).join("notes"), "12345").expect("a file of it");
            assert_eq!(saved_size(path), 9);
            assert_eq!(Saved::read(path).files.keys().collect::<Vec<_>>(), ["notes"]);
        }
        delete(&path).expect("both files go");
        let mut left: Vec<_> = folder.read_dir().expect("the folder").flatten().map(|entry| entry.file_name()).collect();
        left.sort();
        assert_eq!(left, ["night.data", "night.plugin", "night.settings.json", "night.windows.json"]);
        assert!(delete(&path).is_err());
        let _ = std::fs::remove_dir_all(folder);
    }
}
