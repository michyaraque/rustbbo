use std::path::PathBuf;

use crate::Trouble;

const OWN: &str = "CARGO_PLUGIN_HOME";

/// Where the tool remembers things between two runs: a folder inside the one of cargo.
pub fn folder() -> Result<PathBuf, Trouble> {
    let set = |variable: &str| std::env::var_os(variable).filter(|value| !value.is_empty()).map(PathBuf::from);
    let cargo = || set("CARGO_HOME").or_else(|| std::env::home_dir().map(|home| home.join(".cargo")));
    let folder = set(OWN).or_else(|| cargo().map(|cargo| cargo.join("plugin")));
    let folder = folder.ok_or_else(|| Trouble::Plain(format!("say in {OWN} which folder the tool can use")))?;
    std::fs::create_dir_all(&folder).map_err(Trouble::file(&folder))?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tests_leave_what_the_author_uses_alone() {
        let own = std::env::var_os(OWN).map(PathBuf::from).expect(".cargo/config.toml gives the tests a folder of their own");
        assert_eq!(folder().expect("a folder"), own);
        assert!(!own.ends_with(".cargo/plugin"), "{}", own.display());
    }
}
