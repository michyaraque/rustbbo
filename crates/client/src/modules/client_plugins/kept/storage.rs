use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use plugins::files::{LARGEST, is_name, refusal};

use crate::modules::client_plugins::disk::Disk;

/// The files of a plugin, inside its own folder. They are written a moment after they change.
pub struct Storage {
    folder: PathBuf,
    files: BTreeMap<String, Vec<u8>>,
    changed: BTreeSet<String>,
    disk: Disk,
}

/// Reads the files a plugin had saved. It is not done in a frame.
pub fn read(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut left = LARGEST as u64;
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let files = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    files
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok().filter(|name| is_name(name))?;
            left = left.checked_sub(entry.metadata().ok()?.len())?;
            Some((name, std::fs::read(entry.path()).ok()?))
        })
        .collect()
}

impl Storage {
    pub fn new(folder: PathBuf, files: BTreeMap<String, Vec<u8>>, disk: Disk) -> Self {
        Self { folder, files, changed: BTreeSet::new(), disk }
    }

    /// Leaves nothing to be written and gives everything it had.
    pub fn take(&mut self) -> BTreeMap<String, Vec<u8>> {
        self.save();
        std::mem::take(&mut self.files)
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    pub fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        self.files.get(name).cloned()
    }

    pub fn names(&mut self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    /// # Errors
    /// Why it cannot be written, for whoever writes the plugin.
    pub fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let files = &mut self.files;
        if let Some(why) = refusal(files, name, bytes.len()) {
            return Err(why);
        }
        if files.get(name).is_none_or(|kept| kept != bytes) {
            files.insert(name.to_owned(), bytes.to_vec());
            self.changed.insert(name.to_owned());
        }
        Ok(())
    }

    pub fn delete(&mut self, name: &str) {
        if self.files.remove(name).is_some() {
            self.changed.insert(name.to_owned());
        }
    }

    pub fn save(&mut self) {
        for name in std::mem::take(&mut self.changed) {
            let bytes = self.files.get(&name).cloned();
            self.disk.write(self.folder.join(name), bytes);
        }
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(folder: &Path) -> Storage {
        Storage::new(folder.into(), super::read(folder), Disk::default())
    }

    #[test]
    fn files_are_kept_until_they_are_deleted_and_have_a_limit() {
        let folder = std::env::temp_dir().join(format!("plugin-storage-{}", std::process::id()));
        let mut storage = open(&folder);
        assert_eq!((storage.write("a.json", b"one"), storage.write("b.json", b"two")), (Ok(()), Ok(())));
        assert!(storage.write("../c", b"x").is_err() && storage.write("c", &vec![0; LARGEST]).is_err());
        drop(storage);
        let mut storage = open(&folder);
        assert_eq!((storage.read("a.json"), storage.names().len()), (Some(b"one".to_vec()), 2));
        storage.delete("a.json");
        storage.save();
        assert_eq!(open(&folder).names(), ["b.json"]);
        std::fs::remove_dir_all(folder).expect("the folder of the test");
    }
}
