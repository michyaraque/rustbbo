use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Trouble, home, language};

const VARIABLE: &str = "CARGO_PLUGIN_CLIENT";
const REMEMBERED: &str = "client.txt";
const NAME: &str = if cfg!(windows) { "rustbbo.exe" } else { "rustbbo" };
#[cfg(target_os = "macos")]
const USUAL: [&str; 1] = ["/Applications/Rustbbo.app/Contents/MacOS/rustbbo"];
const NOT_FOUND: &str = "the client is not found: download it from https://github.com/michyaraque/rustbbo/releases, open it once and run this \
                         again, or say where it is with --client <file>. It is only asked once";

fn beside_the_tool() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(NAME))
}

fn lines_of(program: &str, arguments: &[&str]) -> Vec<String> {
    let output = Command::new(program).args(arguments).output();
    output.map(|output| String::from_utf8_lossy(&output.stdout).lines().map(|line| line.trim().to_owned()).collect()).unwrap_or_default()
}

/// The client that is open now.
#[cfg(windows)]
fn running() -> Option<PathBuf> {
    let ask = "Get-Process rustbbo -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Path";
    lines_of("powershell", &["-NoProfile", "-NonInteractive", "-Command", ask]).into_iter().next().map(PathBuf::from)
}

#[cfg(not(windows))]
fn running() -> Option<PathBuf> {
    lines_of("ps", &["-axo", "comm="]).into_iter().map(PathBuf::from).find(|path| path.is_absolute() && path.ends_with(NAME))
}

/// The client that opens the links of the hotel, when the player let it.
#[cfg(windows)]
fn installed() -> Option<PathBuf> {
    let lines = lines_of("reg", &["query", r"HKCU\Software\Classes\habbo\shell\open\command", "/ve"]);
    lines.iter().find_map(|line| quoted(line)).map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn installed() -> Option<PathBuf> {
    USUAL.iter().map(PathBuf::from).find(|path| path.is_file())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn installed() -> Option<PathBuf> {
    lines_of("sh", &["-c", "command -v rustbbo"]).into_iter().next().map(PathBuf::from)
}

#[cfg(any(windows, test))]
fn quoted(line: &str) -> Option<&str> {
    line.split('"').nth(1).filter(|path| path.ends_with(".exe"))
}

fn remembered(home: &Path) -> Option<PathBuf> {
    std::fs::read_to_string(home.join(REMEMBERED)).ok().map(|text| PathBuf::from(text.trim()))
}

/// The program of the client: the one that is said, the last one that was used, or one that is found. It is remembered.
pub fn find(said: Option<PathBuf>) -> Result<PathBuf, Trouble> {
    let home = home::folder()?;
    let said = said.or_else(|| std::env::var_os(VARIABLE).filter(|value| !value.is_empty()).map(PathBuf::from));
    let client = if let Some(said) = said {
        let said = if said.is_dir() { said.join(NAME) } else { said };
        std::path::absolute(&said)
            .ok()
            .filter(|path| path.is_file())
            .ok_or_else(|| Trouble::Plain(format!("there is no client in {}", said.display())))?
    } else {
        let places = [|home: &Path| remembered(home), |_: &Path| beside_the_tool(), |_: &Path| running(), |_: &Path| installed()];
        places.iter().find_map(|place| place(&home).filter(|path| path.is_file())).ok_or_else(|| Trouble::Plain(NOT_FOUND.to_owned()))?
    };
    let path = home.join(REMEMBERED);
    std::fs::write(&path, client.display().to_string()).map_err(Trouble::file(&path))?;
    Ok(client)
}

/// How the client is opened to try the plugins of a folder: always in the demo hotel, never in the real one.
///
/// # Errors
/// When no hotel speaks that language.
pub fn command(client: &Path, plugins: &Path, language: Option<&str>) -> Result<Command, Trouble> {
    let mut command = Command::new(client);
    if std::env::var_os("RUST_LOG").is_none() {
        command.env("RUST_LOG", "error,plugin=info");
    }
    if let Some(folder) = client.parent() {
        command.current_dir(folder);
    }
    command.args(["--demo", "--plugins"]).arg(plugins);
    if let Some(language) = language {
        command.args(["--hotel", language::hotel(language)?]);
    }
    command.env_remove("OC_TICKET");
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_taken_from_what_opens_the_links() {
        let line = r#"(Default)    REG_SZ    "D:\Games\rustbbo.exe" --deeplink "%1""#;
        assert_eq!(quoted(line), Some(r"D:\Games\rustbbo.exe"));
        assert_eq!(quoted("ERROR: nothing"), None);
    }
}
