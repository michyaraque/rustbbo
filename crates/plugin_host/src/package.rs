use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Cursor, Read};
use std::path::Path;

use plugins::phrases;
use zip::ZipArchive;

use crate::about::{About, AboutError, Texts};
use crate::picture::{LARGEST_PICTURE, MOST_PICTURES, picture_size};

/// How the file of a plugin ends.
pub const EXTENSION: &str = "plugin";
/// The file of a package with what the plugin says of itself.
pub const ABOUT: &str = "plugin.json";
/// The file of a package with the program.
pub const PROGRAM: &str = "plugin.wasm";
/// The folders of a package with everything else.
pub const FOLDERS: [&str; 3] = ["images", "texts", "views"];
/// Where the pictures of its page are, when it was packed to be shared by hand.
pub const PICTURES: &str = "pictures/";
const LARGEST: u64 = 32 << 20;
const MOST_FILES: usize = 2_000;
/// What the names and the places of so many files take in a package.
const LARGEST_LIST: usize = 1 << 20;
/// The largest file of a plugin, dropped by the player or of the shop: the plugin itself and the pictures of its page.
pub const LARGEST_FILE: usize = LARGEST as usize + MOST_PICTURES * LARGEST_PICTURE + LARGEST_LIST;

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("the plugin cannot be read: {0}")]
    Unreadable(#[from] io::Error),
    #[error("the plugin is not a valid package: {0}")]
    NotAPackage(#[from] zip::result::ZipError),
    #[error("its {ABOUT} is not valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    About(#[from] AboutError),
    #[error("it has no {0}")]
    Missing(&'static str),
    #[error("it is too large")]
    TooLarge,
}

/// Everything of a plugin, in one file or in one folder with the same things inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub about: About,
    pub program: Vec<u8>,
    /// The pictures of its page. They are not kept: `picture` reads one again when it is seen.
    pub pictures: Vec<PackedPicture>,
    files: BTreeMap<String, Vec<u8>>,
}

/// A picture inside of a package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackedPicture {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

fn is_wanted(name: &str) -> bool {
    let mut parts = name.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(ABOUT | PROGRAM), None, _) => true,
        (Some(folder), Some(file), None) => FOLDERS.contains(&folder) && !file.is_empty(),
        _ => false,
    }
}

/// Reads a picture, up to the largest one there can be.
fn picture(from: impl Read) -> io::Result<Vec<u8>> {
    let mut png = Vec::new();
    from.take(LARGEST_PICTURE as u64 + 1).read_to_end(&mut png)?;
    Ok(png)
}

struct Contents {
    files: BTreeMap<String, Vec<u8>>,
    pictures: Vec<PackedPicture>,
    pictures_left: usize,
    left: u64,
}

impl Contents {
    fn new() -> Self {
        Self { files: BTreeMap::new(), pictures: Vec::new(), pictures_left: MOST_PICTURES, left: LARGEST }
    }

    fn add(&mut self, name: String, from: impl Read) -> Result<(), PackageError> {
        let mut bytes = Vec::new();
        from.take(self.left + 1).read_to_end(&mut bytes)?;
        self.left = self.left.checked_sub(bytes.len() as u64).ok_or(PackageError::TooLarge)?;
        self.files.insert(name, bytes);
        if self.files.len() > MOST_FILES { Err(PackageError::TooLarge) } else { Ok(()) }
    }

    /// Measures a picture of the page. One that is wrong or too many is left out: the plugin works without it.
    fn measure(&mut self, name: String, from: impl Read) -> Result<(), PackageError> {
        let Some(left) = self.pictures_left.checked_sub(1) else { return Ok(()) };
        self.pictures_left = left;
        if let Ok((width, height)) = picture_size(&picture(from)?) {
            self.pictures.push(PackedPicture { name, width, height });
        }
        Ok(())
    }

    fn package(mut self) -> Result<Package, PackageError> {
        let about: About = serde_json::from_slice(&self.files.remove(ABOUT).ok_or(PackageError::Missing(ABOUT))?)?;
        about.check()?;
        let program = self.files.remove(PROGRAM).ok_or(PackageError::Missing(PROGRAM))?;
        self.pictures.sort_unstable();
        Ok(Package { about, program, pictures: self.pictures, files: self.files })
    }
}

impl Package {
    /// One with nothing inside but who it is.
    pub fn empty(about: About) -> Self {
        Self { about, program: Vec::new(), pictures: Vec::new(), files: BTreeMap::new() }
    }

    /// The bytes of a package file. One that is too large is not read whole.
    ///
    /// # Errors
    /// When it cannot be read or is too large.
    pub fn bytes_of(path: &Path) -> Result<Vec<u8>, PackageError> {
        let mut bytes = Vec::new();
        File::open(path)?.take(LARGEST_FILE as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > LARGEST_FILE { Err(PackageError::TooLarge) } else { Ok(bytes) }
    }

    /// Reads a package file. Nothing is written to the disk.
    ///
    /// # Errors
    /// When it is not a package, is too large or something is missing.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        if bytes.len() > LARGEST_FILE {
            return Err(PackageError::TooLarge);
        }
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        let mut contents = Contents::new();
        for index in 0..archive.len() {
            let file = archive.by_index(index)?;
            let name = file.name()?.into_owned();
            if is_wanted(&name) {
                contents.add(name, file)?;
            } else if name.starts_with(PICTURES) {
                contents.measure(name, file)?;
            }
        }
        contents.package()
    }

    /// Reads a picture of a package file again, by its name.
    ///
    /// # Errors
    /// When the file is not a package or does not have it.
    pub fn picture(bytes: &[u8], name: &str) -> Result<Vec<u8>, PackageError> {
        Ok(picture(ZipArchive::new(Cursor::new(bytes))?.by_name(name)?)?)
    }

    /// Reads the folder of a plugin that is being written, once it is built.
    ///
    /// # Errors
    /// When a file cannot be read, it is too large or something is missing.
    pub fn from_folder(folder: &Path) -> Result<Self, PackageError> {
        let mut contents = Contents::new();
        for name in [ABOUT, PROGRAM] {
            if folder.join(name).is_file() {
                contents.add(name.to_owned(), File::open(folder.join(name))?)?;
            }
        }
        for inside in FOLDERS {
            let Ok(entries) = folder.join(inside).read_dir() else { continue };
            for entry in entries {
                let entry = entry?;
                if let Some(name) = entry.file_name().to_str().filter(|_| entry.path().is_file()) {
                    contents.add(format!("{inside}/{name}"), File::open(entry.path())?)?;
                }
            }
        }
        contents.package()
    }

    pub fn image(&self, file: &str) -> Option<&[u8]> {
        self.files.get(&format!("images/{file}")).map(Vec::as_slice)
    }

    /// Every image, by its file name.
    pub fn images(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files.iter().filter_map(|(name, bytes)| Some((name.strip_prefix("images/")?, bytes.as_slice())))
    }

    /// The translations of a language: the text as it is written in the plugin, and how it is said. What is wrong in the file is
    /// left out.
    pub fn texts(&self, language: &str) -> Texts {
        let file = self.files.get(&format!("texts/{language}.json"));
        file.map(|bytes| phrases::read(bytes).texts).unwrap_or_default()
    }

    pub fn view(&self, file: &str) -> Option<&str> {
        self.files.get(&format!("views/{file}")).and_then(|bytes| std::str::from_utf8(bytes).ok())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            writer.start_file(*name, SimpleFileOptions::default()).expect("a new file");
            writer.write_all(bytes).expect("the bytes of the file");
        }
        writer.finish().expect("a whole archive").into_inner()
    }

    const ABOUT_IT: &[u8] = br#"{"id":"night-light","version":"1.0.0","name":{"en":"Night light"}}"#;

    #[test]
    fn a_package_carries_all_its_things() {
        let bytes = zipped(&[
            ("plugin.json", ABOUT_IT),
            ("plugin.wasm", b"code"),
            ("images/icon.png", b"png"),
            ("texts/es.json", br#"{"On":"Encendida"}"#),
        ]);
        let package = Package::from_bytes(&bytes).expect("a package");
        assert_eq!((package.about.id.as_str(), package.program.as_slice()), ("night-light", &b"code"[..]));
        assert_eq!((package.image("icon.png"), package.image("other.png")), (Some(&b"png"[..]), None));
        assert_eq!(package.texts("es").get("On").map(String::as_str), Some("Encendida"));
        assert!(package.texts("fr").is_empty());
    }

    #[test]
    fn the_pictures_of_its_page_are_measured_and_read_when_they_are_seen() {
        let png = |width: u32| [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &width.to_be_bytes(), &9u32.to_be_bytes()].concat();
        let (first, second) = (png(20), png(30));
        let mut files = vec![("plugin.json", ABOUT_IT), ("plugin.wasm", b"code"), ("pictures/2.png", second.as_slice())];
        files.extend([
            ("pictures/1.png", first.as_slice()),
            ("pictures/3.png", b"nothing"),
            ("pictures/4.png", &second),
            ("pictures/5.png", &second),
        ]);
        let bytes = zipped(&files);
        let package = Package::from_bytes(&bytes).expect("a package");
        let sizes: Vec<_> = package.pictures.iter().map(|picture| (picture.name.as_str(), picture.width, picture.height)).collect();
        assert_eq!(sizes, [("pictures/1.png", 20, 9), ("pictures/2.png", 30, 9), ("pictures/4.png", 30, 9)]);
        assert_eq!(Package::picture(&bytes, "pictures/1.png").expect("the picture"), first);
        assert!(Package::picture(&bytes, "pictures/3.jpg").is_err());
    }

    #[test]
    fn files_out_of_place_are_not_read() {
        for name in ["../plugin.wasm", "images/../../x", "images/deep/x.png", "/images/x.png", "src/lib.rs", "images/"] {
            assert!(!is_wanted(name), "{name}");
        }
        assert!(is_wanted("images/icon.png") && is_wanted("plugin.json"));
    }

    #[test]
    fn a_package_that_grows_when_it_is_opened_is_refused() {
        let zeros = vec![0; LARGEST as usize];
        let bytes = zipped(&[("plugin.json", ABOUT_IT), ("plugin.wasm", &zeros), ("images/a.png", &zeros), ("images/b.png", &zeros)]);
        assert!(bytes.len() < 1 << 20, "{} bytes", bytes.len());
        assert!(matches!(Package::from_bytes(&bytes), Err(PackageError::TooLarge)));
        let names: Vec<String> = (0..=MOST_FILES).map(|n| format!("images/{n}.png")).collect();
        let many: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
        assert!(matches!(Package::from_bytes(&zipped(&many)), Err(PackageError::TooLarge)));
    }

    #[test]
    fn a_file_that_is_too_large_is_not_read_whole() {
        let path = std::env::temp_dir().join(format!("large-package-{}.plugin", std::process::id()));
        let file = File::create(&path).expect("a file");
        file.set_len(LARGEST_FILE as u64).expect("the largest one");
        assert_eq!(Package::bytes_of(&path).map(|bytes| bytes.len()).ok(), Some(LARGEST_FILE));
        file.set_len(LARGEST_FILE as u64 + 1).expect("one more byte");
        assert!(matches!(Package::bytes_of(&path), Err(PackageError::TooLarge)));
        drop(file);
        std::fs::remove_file(path).expect("the file of the test");
    }

    #[test]
    fn a_package_needs_a_name_and_a_program() {
        assert!(matches!(Package::from_bytes(&zipped(&[("plugin.json", ABOUT_IT)])), Err(PackageError::Missing(PROGRAM))));
        let bad = br#"{"id":"../up","version":"1","name":{}}"#;
        assert!(matches!(
            Package::from_bytes(&zipped(&[("plugin.json", bad), ("plugin.wasm", b"")])),
            Err(PackageError::About(AboutError::Id))
        ));
        assert!(matches!(Package::from_bytes(b"nothing"), Err(PackageError::NotAPackage(_))));
    }
}
