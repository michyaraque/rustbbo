use std::path::{Path, PathBuf};

const PLUGINS: &str = "plugins";
const CACHE: &str = "cache";
#[cfg(target_os = "macos")]
const OWN: &str = "Library/Application Support/Rustbbo";
#[cfg(any(target_os = "macos", test))]
const INSIDE_AN_APP: &str = "Contents/MacOS";

#[cfg(target_os = "macos")]
fn own() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(OWN))
}

#[cfg(any(target_os = "macos", test))]
fn is_in_an_app(program: &Path) -> bool {
    program.parent().is_some_and(|folder| folder.ends_with(INSIDE_AN_APP))
}

pub fn plugins() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|program| program.parent().map(Path::to_owned));
    #[cfg(target_os = "macos")]
    let beside = own().or(beside);
    beside.unwrap_or_default().join(PLUGINS)
}

pub fn cache() -> PathBuf {
    #[cfg(target_os = "macos")]
    if std::env::current_exe().is_ok_and(|program| is_in_an_app(&program)) {
        return own().unwrap_or_default().join(CACHE);
    }
    CACHE.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_does_not_depend_on_where_the_client_is_opened() {
        let folder = plugins();
        assert!(folder.is_absolute() && folder.ends_with(PLUGINS), "{}", folder.display());
    }

    #[test]
    fn only_the_program_of_an_app_has_its_cache_elsewhere() {
        assert!(is_in_an_app(Path::new("/Applications/Rustbbo.app/Contents/MacOS/rustbbo")));
        assert!(!is_in_an_app(Path::new("/Users/someone/Downloads/rustbbo")));
        assert_eq!(cache(), Path::new(CACHE));
    }
}
