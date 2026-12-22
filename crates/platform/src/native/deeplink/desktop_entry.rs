use std::io;
use std::path::{Path, PathBuf};

use super::programs::output;
use crate::exchange::LinkHandler;

const TOOL: &str = "xdg-mime";
const DATA_HOME: &str = "XDG_DATA_HOME";
const CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const CHOICES: &str = "mimeapps.list";
const HOME: &str = "HOME";
const PREVIOUS: &str = "X-Previous-Handler=";
const EXEC: &str = "Exec=";

fn own_folder(variable: &str, default: &str) -> io::Result<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let folder = set(variable).or_else(|| set(HOME).map(|home| home.join(default)));
    folder.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))
}

fn applications() -> io::Result<PathBuf> {
    own_folder(DATA_HOME, ".local/share").map(|data| data.join("applications"))
}

fn is_plain(path: &str) -> bool {
    path.chars().all(|c| c.is_alphanumeric() || "/._-+".contains(c))
}

fn quoted(path: &Path) -> String {
    let path = path.to_string_lossy();
    if is_plain(&path) {
        return path.into_owned();
    }
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '\\' => out.push_str(r"\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

impl LinkHandler<'_> {
    fn mime(&self) -> String {
        format!("x-scheme-handler/{}", self.scheme)
    }

    fn entry_name(&self) -> String {
        format!("{}-{}-links.desktop", self.name.to_lowercase(), self.scheme)
    }

    fn entry(&self, program: &Path, folder: &Path, previous: &str) -> String {
        let (name, mime, argument) = (self.name, self.mime(), self.argument);
        let (program, folder) = (quoted(program), quoted(folder));
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\n{EXEC}{program} --folder {folder} {argument} %u\nTerminal=false\nNoDisplay=true\nMimeType={mime};\n{PREVIOUS}{previous}\n"
        )
    }

    fn current(&self) -> io::Result<String> {
        output(TOOL, ["query", "default", &self.mime()])
    }

    fn is_chosen(&self) -> io::Result<bool> {
        if self.current()? == self.entry_name() {
            return Ok(true);
        }
        let choices = std::fs::read_to_string(own_folder(CONFIG_HOME, ".config")?.join(CHOICES)).unwrap_or_default();
        let ours = format!("{}={}", self.mime(), self.entry_name());
        Ok(choices.lines().any(|line| line.trim_end_matches(';') == ours))
    }

    fn is_claimed_by(&self, program: &Path) -> io::Result<bool> {
        let entry = std::fs::read_to_string(applications()?.join(self.entry_name()))?;
        let ours = format!("{EXEC}{} ", quoted(program));
        Ok(entry.lines().any(|line| line.starts_with(&ours)) && self.is_chosen()?)
    }

    fn claim_for(&self, program: &Path, folder: &Path) -> io::Result<()> {
        let applications = applications()?;
        let file = applications.join(self.entry_name());
        let previous = if self.is_chosen()? { previous(&file) } else { self.current()? };
        std::fs::create_dir_all(applications)?;
        std::fs::write(&file, self.entry(program, folder, &previous))?;
        output(TOOL, ["default", &self.entry_name(), &self.mime()]).map(drop)
    }

    fn release_from(&self, program: &Path) -> io::Result<()> {
        if !self.is_claimed_by(program)? {
            return Ok(());
        }
        let file = applications()?.join(self.entry_name());
        let previous = previous(&file);
        if !previous.is_empty() {
            output(TOOL, ["default", &previous, &self.mime()])?;
        }
        std::fs::remove_file(file)
    }
}

fn previous(file: &Path) -> String {
    let entry = std::fs::read_to_string(file).unwrap_or_default();
    entry.lines().find_map(|line| line.strip_prefix(PREVIOUS)).unwrap_or_default().to_string()
}

pub fn is_supported() -> bool {
    output(TOOL, ["--version"]).is_ok()
}

pub fn is_claimed(handler: LinkHandler) -> bool {
    std::env::current_exe().and_then(|program| handler.is_claimed_by(&program)).unwrap_or(false)
}

pub fn claim(handler: LinkHandler) -> io::Result<()> {
    handler.claim_for(&std::env::current_exe()?, &std::env::current_dir()?)
}

pub fn release(handler: LinkHandler) -> io::Result<()> {
    handler.release_from(&std::env::current_exe()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDLER: LinkHandler = LinkHandler { scheme: "sample", argument: "--deeplink", name: "Sample" };

    #[test]
    fn the_entry_runs_the_program_with_the_link() {
        let entry = HANDLER.entry(Path::new("/opt/my games/100%/play"), Path::new("/home/a$b"), "other.desktop");
        assert!(entry.contains("\nExec=\"/opt/my games/100%%/play\" --folder \"/home/a\\\\$b\" --deeplink %u\n"));
        assert!(entry.contains("\nMimeType=x-scheme-handler/sample;\nX-Previous-Handler=other.desktop\n"));
    }

    #[test]
    fn plain_paths_are_not_quoted() {
        assert_eq!(quoted(Path::new("/opt/games/play-1.0")), "/opt/games/play-1.0");
        assert_eq!(quoted(Path::new("/opt/my games/play")), "\"/opt/my games/play\"");
    }

    #[test]
    #[ignore = "changes the link handlers of the desktop"]
    fn the_previous_program_gets_its_links_back() {
        let applications = applications().unwrap();
        std::fs::create_dir_all(&applications).unwrap();
        let other = "[Desktop Entry]\nType=Application\nName=Other\nExec=true %u\nMimeType=x-scheme-handler/sample;\n";
        std::fs::write(applications.join("other-sample.desktop"), other).unwrap();
        output(TOOL, ["default", "other-sample.desktop", &HANDLER.mime()]).unwrap();
        let (first, second) = (Path::new("/bin/true"), Path::new("/opt/a folder/two"));
        HANDLER.claim_for(first, Path::new("/tmp")).unwrap();
        assert!(HANDLER.is_claimed_by(first).unwrap() && !HANDLER.is_claimed_by(second).unwrap());
        HANDLER.claim_for(second, Path::new("/tmp")).unwrap();
        assert!(HANDLER.is_claimed_by(second).unwrap());
        HANDLER.release_from(second).unwrap();
        assert_eq!(HANDLER.current().unwrap(), "other-sample.desktop");
        std::fs::remove_file(applications.join("other-sample.desktop")).unwrap();
    }
}
