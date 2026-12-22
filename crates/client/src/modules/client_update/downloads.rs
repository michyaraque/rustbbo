use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use platform::update::Version;

use super::source;

const FOLDER: &str = "update";

#[derive(Debug, Clone)]
pub struct Downloads {
    folder: PathBuf,
}

pub struct Download {
    pub name: String,
    pub archive: Vec<u8>,
    pub signature: Vec<u8>,
}

fn read_bounded(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    if fs::metadata(path)?.len() > limit as u64 {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    fs::read(path)
}

impl Downloads {
    pub fn inside(cache: &Path) -> Self {
        Self { folder: std::path::absolute(cache).unwrap_or_else(|_| cache.into()).join(FOLDER) }
    }

    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let part = self.folder.join(format!("{name}.{}.part", std::process::id()));
        fs::write(&part, bytes).and_then(|()| fs::rename(&part, self.folder.join(name))).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
    }

    pub fn store(&self, download: &Download) -> io::Result<()> {
        self.clear()?;
        fs::create_dir_all(&self.folder)?;
        self.write(&source::signature_name(&download.name), &download.signature)?;
        self.write(&download.name, &download.archive)
    }

    pub fn load(&self, version: Version) -> io::Result<Download> {
        let name = source::archive_name(version).ok_or(io::ErrorKind::NotFound)?;
        let archive = read_bounded(&self.folder.join(&name), source::LARGEST_ARCHIVE)?;
        let signature = read_bounded(&self.folder.join(source::signature_name(&name)), source::LARGEST_SIGNATURE)?;
        Ok(Download { name, archive, signature })
    }

    pub fn kept(&self, current: Version) -> Option<Version> {
        let files = fs::read_dir(&self.folder).ok()?;
        let newest = files.filter_map(|file| source::archive_version(file.ok()?.file_name().to_str()?)).max();
        let kept = newest.filter(|&version| version > current);
        if kept.is_none() {
            let _ = self.clear();
        }
        kept
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.folder) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_kept_until_it_is_old_or_unwanted() {
        let cache = std::env::temp_dir().join(format!("downloads-{}", std::process::id()));
        let downloads = Downloads::inside(&cache);
        let version = Version::new(1, 3, 0);
        let Some(name) = source::archive_name(version) else { return };
        assert_eq!(downloads.kept(Version::new(1, 2, 0)), None);
        downloads.store(&Download { name, archive: b"archive".to_vec(), signature: b"signature".to_vec() }).expect("a kept download");
        assert_eq!(downloads.kept(Version::new(1, 2, 0)), Some(version));
        assert_eq!(downloads.load(version).map(|d| (d.archive, d.signature)).ok(), Some((b"archive".to_vec(), b"signature".to_vec())));
        assert_eq!(downloads.kept(version), None, "the version that runs already");
        assert!(!downloads.folder.exists());
        assert!(downloads.load(version).is_err());
        let _ = fs::remove_dir_all(cache);
    }
}
