use std::io;
use std::path::{Path, PathBuf};

const HOME: [&str; 2] = ["USERPROFILE", "HOME"];
const DOWNLOADS: &str = "Downloads";

pub fn read(path: &str) -> io::Result<Vec<u8>> {
    std::fs::read(path)
}

fn downloads() -> Option<PathBuf> {
    HOME.iter().find_map(std::env::var_os).map(|home| Path::new(&home).join(DOWNLOADS)).filter(|folder| folder.is_dir())
}

pub fn save_download(name: &str, bytes: &[u8]) -> io::Result<String> {
    let folder = downloads().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no downloads folder"))?;
    let path = folder.join(name);
    std::fs::write(&path, bytes)?;
    Ok(path.display().to_string())
}
