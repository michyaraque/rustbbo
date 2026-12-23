//! The files the tool reads and writes.

use std::path::{Path, PathBuf};

use crate::Trouble;

/// Writes a file, and the folder where it goes when there is none.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, bytes)).map_err(Trouble::file(path))
}

/// Writes a file so that nobody reads half of it.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    let half = path.with_extension("half");
    write(&half, bytes)?;
    std::fs::rename(&half, path).map_err(Trouble::file(path))
}

/// The files of a folder of the plugin. A link would put in the package a file of another place of the computer.
pub fn own_files(folder: &Path) -> Result<Vec<PathBuf>, Trouble> {
    let is_link = |path: &Path| path.symlink_metadata().is_ok_and(|data| data.is_symlink());
    let entries = folder.read_dir().into_iter().flatten().flatten().map(|entry| entry.path());
    let mut paths: Vec<PathBuf> = entries.filter(|path| path.is_file() || is_link(path)).collect();
    paths.sort();
    match std::iter::once(folder).chain(paths.iter().map(PathBuf::as_path)).find(|path| is_link(path)) {
        Some(link) => Err(Trouble::Plain(format!("{} is a link to another place: put the file itself there", link.display()))),
        None => Ok(paths),
    }
}
