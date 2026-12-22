use std::io::{Cursor, Read};
use std::path::{Component, Path};

use flate2::read::GzDecoder;

use crate::update::{Package, UnpackError};

fn unreadable(error: impl ToString) -> UnpackError {
    UnpackError::Unreadable(error.to_string())
}

fn read_bounded(source: impl Read, limit: usize) -> Result<Vec<u8>, UnpackError> {
    let mut bytes = Vec::new();
    source.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    if bytes.len() > limit { Err(UnpackError::TooLarge) } else { Ok(bytes) }
}

fn is_named(path: &Path, name: &str) -> bool {
    let mut parts = path.components().filter(|part| *part != Component::CurDir);
    parts.next() == Some(Component::Normal(name.as_ref())) && parts.next().is_none()
}

pub fn unpack(package: Package, archive: &[u8], name: &str, limit: usize) -> Result<Vec<u8>, UnpackError> {
    let missing = || UnpackError::Missing(name.into());
    match package {
        Package::Zip => {
            let mut archive = zip::ZipArchive::new(Cursor::new(archive)).map_err(unreadable)?;
            let index = archive.index_for_name(name).ok_or_else(missing)?;
            let file = archive.by_index(index).map_err(unreadable)?;
            if !file.is_file() {
                return Err(missing());
            }
            read_bounded(file, limit)
        }
        Package::TarGz => {
            let mut archive = tar::Archive::new(GzDecoder::new(archive));
            for entry in archive.entries().map_err(unreadable)? {
                let entry = entry.map_err(unreadable)?;
                if entry.header().entry_type().is_file() && is_named(&entry.path().map_err(unreadable)?, name) {
                    return read_bounded(entry, limit);
                }
            }
            Err(missing())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            writer.start_file(*name, SimpleFileOptions::default()).expect("a file");
            writer.write_all(bytes).expect("its bytes");
        }
        writer.finish().expect("an archive").into_inner()
    }

    fn tarred(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, bytes) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            builder.append_data(&mut header, name, *bytes).expect("a file");
        }
        builder.into_inner().and_then(GzEncoder::finish).expect("an archive")
    }

    #[test]
    fn only_the_named_executable_is_read() {
        let files: [(&str, &[u8]); 3] = [("README.md", b"read"), ("bin/app", b"other"), ("app", b"program")];
        for (package, archive) in [(Package::Zip, zipped(&files)), (Package::TarGz, tarred(&files))] {
            assert_eq!(unpack(package, &archive, "app", 100).expect("the program"), b"program");
            assert!(matches!(unpack(package, &archive, "App", 100), Err(UnpackError::Missing(_))));
        }
    }

    #[test]
    fn an_executable_in_another_folder_does_not_count() {
        let files: [(&str, &[u8]); 1] = [("bin/app", b"program")];
        for (package, archive) in [(Package::Zip, zipped(&files)), (Package::TarGz, tarred(&files))] {
            assert!(matches!(unpack(package, &archive, "app", 100), Err(UnpackError::Missing(_))));
        }
        assert!(matches!(unpack(Package::Zip, &zipped(&[("../app", b"program")]), "app", 100), Err(UnpackError::Missing(_))));
        assert!(!is_named(Path::new("../app"), "app"));
        assert!(!is_named(Path::new("/app"), "app"));
        assert!(is_named(Path::new("./app"), "app"));
    }

    #[test]
    fn an_executable_that_unpacks_too_large_is_refused() {
        let files: [(&str, &[u8]); 1] = [("app", &[0; 5000])];
        for (package, archive) in [(Package::Zip, zipped(&files)), (Package::TarGz, tarred(&files))] {
            assert!(archive.len() < 1000);
            assert!(matches!(unpack(package, &archive, "app", 4999), Err(UnpackError::TooLarge)));
        }
    }

    #[test]
    fn a_damaged_package_is_an_error() {
        for package in [Package::Zip, Package::TarGz] {
            assert!(unpack(package, b"not an archive at all", "app", 100).is_err());
        }
    }
}
