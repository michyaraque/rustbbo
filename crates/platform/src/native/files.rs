use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const HOME: [&str; 2] = ["USERPROFILE", "HOME"];
const DOWNLOADS: &str = "Downloads";
const PART: &str = ".part";

pub fn read(path: &str) -> io::Result<Vec<u8>> {
    fs::read(path)
}

fn downloads() -> Option<PathBuf> {
    HOME.iter().find_map(std::env::var_os).map(|home| Path::new(&home).join(DOWNLOADS)).filter(|folder| folder.is_dir())
}

pub fn save_download(name: &str, bytes: &[u8]) -> io::Result<String> {
    let folder = downloads().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no downloads folder"))?;
    let path = folder.join(name);
    fs::write(&path, bytes)?;
    Ok(path.display().to_string())
}

fn put(part: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(part)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Writes a file whole or not at all: whoever reads it finds what it had before or what it has now, and never a part.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidFilename)?;
    let part = path.with_file_name(format!(".{}.{}{PART}", name.to_string_lossy(), std::process::id()));
    put(&part, bytes).and_then(|()| fs::rename(&part, path)).inspect_err(|_| {
        let _ = fs::remove_file(&part);
    })
}

/// Whether a file is what `replace` leaves when the program is closed in the middle of it.
pub fn is_part(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(PART)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole_or_stays_as_it_was() {
        let folder = std::env::temp_dir().join(format!("replaced-files-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join("options.json");
        replace(&file, b"first").expect("a new file");
        replace(&file, b"second").expect("the same file");
        assert_eq!(fs::read(&file).expect("the file"), b"second");
        let taken = folder.join("taken");
        fs::create_dir_all(taken.join("inside")).expect("a folder where the file goes");
        assert!(replace(&taken, b"x").is_err());
        let mut left: Vec<_> = folder.read_dir().expect("the folder").flatten().map(|entry| entry.file_name()).collect();
        left.sort();
        assert_eq!(left, ["options.json", "taken"], "nothing half written is left");
        assert!(is_part(".options.json.7.part") && !is_part("options.json") && !is_part("notes.part"));
        fs::remove_dir_all(folder).expect("the folder of the test");
    }
}
