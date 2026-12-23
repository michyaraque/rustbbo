use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use plugin_host::{ABOUT, EXTENSION, FOLDERS, MOST_PICTURES, PICTURES, PROGRAM, picture_name};
use serde::Deserialize;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::Trouble;
use crate::files::{self, own_files};
use crate::project::Project;

pub const TARGET: &str = "wasm32-unknown-unknown";

#[derive(Deserialize)]
struct Metadata {
    target_directory: PathBuf,
}

/// The program keeps the paths of its code to explain where it breaks: they are cut before the name of the user of the computer.
fn without_home(project: &Path, homes: &[(PathBuf, &str)]) -> String {
    let folders = homes.iter().map(|(folder, name)| (folder.as_path(), *name)).chain([(project, ".")]);
    let flags: Vec<String> = folders.map(|(folder, name)| format!("'--remap-path-prefix={}={name}'", folder.display())).collect();
    format!("target.{TARGET}.rustflags=[{}]", flags.join(", "))
}

fn homes() -> Vec<(PathBuf, &'static str)> {
    let folder = |variable: &str| std::env::var_os(variable).map(PathBuf::from);
    let home = folder("USERPROFILE").or_else(|| folder("HOME"));
    let cargo = folder("CARGO_HOME").or_else(|| home.as_ref().map(|home| home.join(".cargo")));
    home.map(|home| (home, "home")).into_iter().chain(cargo.map(|cargo| (cargo, "cargo"))).collect()
}

pub fn cargo(project: &Project) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(&project.folder);
    command
}

pub fn rustc(project: &Project) -> Command {
    let mut command = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    command.current_dir(&project.folder);
    command
}

fn target_folder(project: &Project) -> Result<PathBuf, Trouble> {
    let output =
        cargo(project).args(["metadata", "--no-deps", "--format-version", "1"]).output().map_err(Trouble::file(Path::new("cargo")))?;
    let metadata: Metadata =
        serde_json::from_slice(&output.stdout).map_err(|_| Trouble::Plain(String::from_utf8_lossy(&output.stderr).into_owned()))?;
    Ok(metadata.target_directory)
}

/// Builds the program and returns it.
pub fn program(project: &Project) -> Result<Vec<u8>, Trouble> {
    let status = cargo(project)
        .args(["build", "--quiet", "--release", "--target", TARGET])
        .arg("--config")
        .arg(without_home(&project.folder, &homes()))
        .status()
        .map_err(Trouble::file(Path::new("cargo")))?;
    if !status.success() {
        return Err(Trouble::Plain(format!("it does not build. If the target is missing, install it with: rustup target add {TARGET}")));
    }
    let path = target_folder(project)?.join(TARGET).join("release").join(project.program());
    std::fs::read(&path).map_err(Trouble::file(&path))
}

/// Everything that goes in a package, with the names it has inside.
pub fn contents(project: &Project, program: Vec<u8>) -> Result<Vec<(String, Vec<u8>)>, Trouble> {
    let about = serde_json::to_vec_pretty(&project.about).map_err(|e| Trouble::Plain(e.to_string()))?;
    let mut files = vec![(ABOUT.to_owned(), about), (PROGRAM.to_owned(), program)];
    for folder in FOLDERS {
        let paths = own_files(&project.folder.join(folder))?;
        for path in paths {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
            files.push((format!("{folder}/{name}"), std::fs::read(&path).map_err(Trouble::file(&path))?));
        }
    }
    Ok(files)
}

/// Writes them in one file. The same contents always give the same file.
pub fn zipped(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Trouble> {
    let trouble = |e: &dyn std::fmt::Display| Trouble::Plain(format!("the package cannot be written: {e}"));
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(name, SimpleFileOptions::default()).map_err(|e| trouble(&e))?;
        writer.write_all(bytes).map_err(|e| trouble(&e))?;
    }
    Ok(writer.finish().map_err(|e| trouble(&e))?.into_inner())
}

/// Writes a package to share by hand, which has everything inside: also the pictures of its page.
pub fn pack_alone(project: &Project, folder: &Path) -> Result<PathBuf, Trouble> {
    let mut files = contents(project, program(project)?)?;
    let numbered = (1..).zip(project.pictures()?);
    files.extend(numbered.map(|(number, picture): (usize, _)| (format!("{PICTURES}{number}.png"), picture)));
    let bytes = zipped(&files)?;
    plugin_host::Package::from_bytes(&bytes)?;
    let path = folder.join(format!("{}.{EXTENSION}", project.about.id));
    files::write(&path, &bytes)?;
    Ok(path)
}

/// Writes the package in the folder of a list, with its pictures beside it: the shop downloads each one when it is seen.
pub fn pack_for_a_list(project: &Project, folder: &Path) -> Result<PathBuf, Trouble> {
    let bytes = zipped(&contents(project, program(project)?)?)?;
    plugin_host::Package::from_bytes(&bytes)?;
    let id = &project.about.id;
    let write = |name: String, bytes: &[u8]| {
        let path = folder.join(name);
        files::write(&path, bytes).map(|()| path)
    };
    let pictures = project.pictures()?;
    for number in 1..=MOST_PICTURES {
        match pictures.get(number - 1) {
            Some(picture) => drop(write(picture_name(id, number), picture)?),
            None => drop(std::fs::remove_file(folder.join(picture_name(id, number)))),
        }
    }
    write(format!("{id}.{EXTENSION}"), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_the_user_is_not_written_in_the_program() {
        let flags = without_home(Path::new("/home/pip/night-light"), &[(PathBuf::from("/home/pip"), "home")]);
        let expected =
            "target.wasm32-unknown-unknown.rustflags=['--remap-path-prefix=/home/pip=home', '--remap-path-prefix=/home/pip/night-light=.']";
        assert_eq!(flags, expected);
    }

    #[test]
    fn a_link_to_another_place_does_not_go_in_the_package() {
        let folder = std::env::temp_dir().join(format!("plugin-links-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("images")).expect("a folder");
        std::fs::write(folder.join("secret"), "mine").expect("a file");
        std::fs::write(folder.join("images").join("icon.png"), "png").expect("a file");
        assert_eq!(own_files(&folder.join("images")).expect("its files").len(), 1);
        assert_eq!(own_files(&folder.join("texts")).expect("no files").len(), 0);
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(folder.join("secret"), folder.join("images").join("a.png"));
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(folder.join("secret"), folder.join("images").join("a.png"));
        if linked.is_ok() {
            assert!(own_files(&folder.join("images")).is_err_and(|e| e.to_string().contains("a.png")));
        }
        std::fs::remove_dir_all(folder).expect("the folder of the test");
    }

    #[test]
    fn a_packed_plugin_is_read_back_and_is_always_the_same() {
        let about = br#"{"id":"night-light","version":"1.0.0","name":{"en":"Night light"}}"#.to_vec();
        let files = [("plugin.json".to_owned(), about), ("plugin.wasm".to_owned(), vec![1, 2, 3]), ("images/icon.png".to_owned(), vec![4])];
        let bytes = zipped(&files).expect("a package");
        let package = plugin_host::Package::from_bytes(&bytes).expect("the same plugin");
        assert_eq!((package.program.as_slice(), package.image("icon.png")), (&[1, 2, 3][..], Some(&[4][..])));
        assert_eq!(bytes, zipped(&files).expect("a package"));
    }
}
