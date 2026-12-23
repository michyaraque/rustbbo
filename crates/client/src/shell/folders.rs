use std::path::{Path, PathBuf};

const PLUGINS: &str = "plugins";
#[cfg(target_os = "macos")]
const OWN: &str = "Library/Application Support/Rustbbo";

pub fn plugins() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|program| program.parent().map(Path::to_owned));
    #[cfg(target_os = "macos")]
    let beside = std::env::home_dir().map(|home| home.join(OWN)).or(beside);
    beside.unwrap_or_default().join(PLUGINS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_does_not_depend_on_where_the_client_is_opened() {
        let folder = plugins();
        assert!(folder.is_absolute() && folder.ends_with(PLUGINS), "{}", folder.display());
    }
}
