//! A plugin that somebody gave to the player in a file, which they drop on the client.

use std::path::Path;

use plugin_host::{EXTENSION, Engine, Package};

use super::record::Wants;
use super::shelf::{Trouble, Trust};
use super::shop::{Fetched, Problem};
use super::summary::Summary;
use crate::modules::client_plugins::opened::Opened;

/// Why a file is of no use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Useless {
    Trouble(Trouble),
    /// It is right, and it cannot be kept.
    Problem(Problem),
}

/// One that is read and waits beside the others until the player answers.
#[derive(Debug)]
pub struct Handed {
    pub summary: Summary,
    pub file: Fetched,
}

/// Whether a file may be a plugin, by its name.
pub fn is_plugin(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

/// Reads a plugin and leaves a copy in the folder of the client that does not run yet. Its words are in this language.
///
/// # Errors
/// When it is not a plugin, is not for this client or cannot be kept.
pub fn take(path: &Path, folder: &Path, language: &str) -> Result<Handed, Useless> {
    let damaged = |error: &dyn std::fmt::Display| {
        log::info!("{} is not added: {error}", path.display());
        Useless::Trouble(Trouble::Damaged)
    };
    let bytes = Package::bytes_of(path).map_err(|e| damaged(&e))?;
    let opened = Opened::new(&Engine::default(), Package::from_bytes(&bytes), Trust::OfThePlayer);
    let Opened { package, machine, .. } = opened.map_err(|e| {
        log::info!("{} is not added: {e}", path.display());
        Useless::Trouble(Trouble::from(&e))
    })?;
    let summary = Summary::of(&package, &machine, language);
    let wants: Wants = summary.wants();
    let file = Fetched::keep(&summary.about.id, wants, &bytes, folder).map_err(Useless::Problem)?;
    Ok(Handed { summary, file })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_of_plugins_are_looked_at() {
        assert!(is_plugin(Path::new("a/night-light.plugin")) && is_plugin(Path::new("A.PLUGIN")));
        assert!(!is_plugin(Path::new("a/photo.png")) && !is_plugin(Path::new("plugin")));
    }

    #[test]
    fn a_file_that_is_no_plugin_leaves_nothing_behind() {
        let folder = std::env::temp_dir().join(format!("handed-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join("fake.plugin");
        std::fs::write(&file, b"nothing").expect("a file");
        let taken = take(&file, &folder.join("plugins"), "en").map(|handed| handed.summary);
        assert_eq!(taken, Err(Useless::Trouble(Trouble::Damaged)));
        assert!(!folder.join("plugins").exists());
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }
}
